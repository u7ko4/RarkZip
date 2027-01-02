use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::archive::{open_archive, test_password, ArchiveInfo, OpenOptions};
use crate::error::{EngineError, Result};
use crate::format::{ArchiveFormat, Codepage};
use crate::paths::{archive_stem, unique_path};
use crate::progress::{check_cancelled, PasswordPrompt, Phase, Progress, ProgressSink};
use crate::security::{delete_to_recycle, read_motw};
use crate::sniff;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ExtractMode {
    /// 智能解压：按包内结构决定目标。
    #[default]
    Smart,
    /// 解压到压缩包所在目录。
    Here,
    /// 解压到与压缩包同名的文件夹。
    Folder,
    /// 解压到指定目录。
    Custom(PathBuf),
}

#[derive(Debug, Clone)]
pub struct ExtractOptions {
    pub mode: ExtractMode,
    /// 已确认可用的密码（父包密码或用户输入）。
    pub password: Option<String>,
    /// 自动尝试的候选密码（密码本顺序）；嵌套包会先用已验证密码，再试这里。
    pub passwords: Vec<String>,
    pub codepage: Codepage,
    /// 只解压这些条目索引；None 表示全部。目录索引会自动展开。
    pub selected: Option<Vec<usize>>,
    pub overwrite: bool,
    pub strip_root: bool,
    pub propagate_motw: bool,
    /// 嵌套解压剩余深度；0 表示不展开。
    pub nested_depth: u8,
    pub delete_archive: bool,
    /// 解压产物写入后执行 Windows AMSI 扫描。
    pub amsi_scan: bool,
    /// AMSI 单文件扫描缓冲上限（KB）。
    pub amsi_buffer_kb: u32,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            mode: ExtractMode::Smart,
            password: None,
            passwords: Vec::new(),
            codepage: Codepage::Auto,
            selected: None,
            overwrite: true,
            strip_root: false,
            propagate_motw: true,
            nested_depth: 3,
            delete_archive: false,
            amsi_scan: false,
            amsi_buffer_kb: 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractOutcome {
    pub dest: PathBuf,
    pub format: ArchiveFormat,
    pub files: usize,
    pub dirs: usize,
    pub bytes: u64,
    pub nested_archives: usize,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SmartTarget {
    pub dest: PathBuf,
    /// 单根文件夹直达时需要剥掉的前缀。
    pub strip_prefix: Option<String>,
    pub reason: String,
}

/// 智能解压目标决策：
/// 1. 单个文件 → 当前目录；
/// 2. 单个根文件夹 → 当前目录，保留该根文件夹；
/// 3. 其他结构 → 与压缩包同名的文件夹。
///
/// 若直接解压到当前目录会覆盖压缩包自身（例如 `same.zip` 内含 `same.zip`
/// 文件或文件夹），改为解压到不冲突的同名文件夹，避免创建/写入失败。
pub fn smart_target(path: &Path, info: &ArchiveInfo) -> SmartTarget {
    smart_target_with_strip(path, info, false)
}

fn smart_target_with_strip(path: &Path, info: &ArchiveInfo, strip_root: bool) -> SmartTarget {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let files: Vec<_> = info.entries.iter().filter(|entry| !entry.is_dir).collect();
    let protected = protected_targets(path);
    let strip = if strip_root { single_root(info) } else { None };

    if info.entries.len() == 1 && files.len() == 1 {
        if targets_collide(info, &parent, strip.as_deref(), &protected) {
            return SmartTarget {
                dest: unique_path(&parent, &archive_stem(path), None),
                strip_prefix: None,
                reason: "与压缩包同名：改解压到不冲突的同名文件夹".to_string(),
            };
        }
        return SmartTarget {
            dest: parent,
            strip_prefix: None,
            reason: "单文件：解压到当前目录".to_string(),
        };
    }

    if single_root(info).is_some() {
        if targets_collide(info, &parent, strip.as_deref(), &protected) {
            return SmartTarget {
                dest: unique_path(&parent, &archive_stem(path), None),
                strip_prefix: None,
                reason: "与压缩包同名：改解压到不冲突的同名文件夹".to_string(),
            };
        }
        return SmartTarget {
            dest: parent,
            strip_prefix: None,
            reason: "单根文件夹：解压到当前目录并保留根文件夹".to_string(),
        };
    }

    let folder = unique_path(&parent, &archive_stem(path), None);
    SmartTarget {
        dest: folder,
        strip_prefix: None,
        reason: "多根条目：解压到不冲突的同名文件夹".to_string(),
    }
}

/// 解压时不可覆盖的源文件（压缩包本身及其分卷）。
fn protected_targets(path: &Path) -> HashSet<String> {
    let mut keys = HashSet::new();
    keys.insert(path_key(path));
    if let Ok(parts) = crate::volumes::part_paths(path) {
        for part in parts {
            keys.insert(path_key(&part));
        }
    }
    keys
}

fn path_key(path: &Path) -> String {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.to_string_lossy().replace('/', "\\");
    let trimmed = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    if cfg!(windows) {
        trimmed.to_lowercase()
    } else {
        trimmed
    }
}

fn strip_entry_prefix_for_match<'a>(name: &'a str, prefix: Option<&str>) -> &'a str {
    match prefix {
        Some(prefix) if !prefix.is_empty() => {
            let with_slash = format!("{prefix}/");
            name.strip_prefix(&with_slash)
                .or_else(|| (name == prefix).then_some(""))
                .unwrap_or(name)
        }
        _ => name,
    }
}

/// 判断按当前目标目录解压时，是否有条目（或其父目录）会写到源压缩包/分卷上。
fn targets_collide(
    info: &ArchiveInfo,
    dest: &Path,
    strip_prefix: Option<&str>,
    protected: &HashSet<String>,
) -> bool {
    if protected.contains(&path_key(dest)) {
        return true;
    }
    for entry in &info.entries {
        if entry.path.is_empty() {
            continue;
        }
        let relative = strip_entry_prefix_for_match(&entry.path, strip_prefix);
        if relative.is_empty() {
            continue;
        }
        let Ok(segments) = crate::paths::entry_segments(relative) else {
            continue;
        };
        let mut candidate = dest.to_path_buf();
        for segment in segments {
            candidate.push(segment);
            if protected.contains(&path_key(&candidate)) {
                return true;
            }
        }
    }
    false
}

fn single_root(info: &ArchiveInfo) -> Option<String> {
    let mut root: Option<String> = None;
    for entry in &info.entries {
        if entry.path.is_empty() {
            continue;
        }
        let first = entry.path.split('/').next()?.to_string();
        if !entry.path.contains('/') && !entry.is_dir {
            // 顶层文件说明不是“单一根文件夹”。
            return None;
        }
        match &root {
            Some(existing) if existing != &first => return None,
            None => root = Some(first),
            _ => {}
        }
    }
    root
}

/// 解压归档；成功后通知资源管理器刷新目标目录。
pub fn extract_archive(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
) -> Result<ExtractOutcome> {
    let outcome = extract_archive_impl(path, options, sink)?;
    crate::shell_notify::directory_updated(&outcome.dest);
    if options.delete_archive {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            crate::shell_notify::directory_updated(parent);
        }
    }
    Ok(outcome)
}

/// 与 [`extract_archive`] 相同，但不通知资源管理器。
///
/// 供预览、缩略图、重命名冲突等临时解压使用，避免刷新临时目录。
pub fn extract_archive_quiet(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
) -> Result<ExtractOutcome> {
    extract_archive_impl(path, options, sink)
}

fn extract_archive_impl(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
) -> Result<ExtractOutcome> {
    let mut visited = HashSet::new();
    let depth = options.nested_depth;
    extract_inner(path, options, sink, depth, &mut visited, false)
}

/// 打开归档并自动解决密码：
///
/// 1. 已确认的密码（首层密码本命中的密码 / 父包密码）；
/// 2. 空密码；
/// 3. 首层仅对能快速校验密码的格式按密码本顺序尝试；嵌套层对所有格式
///    尝试密码本，因为嵌套密码通常复用首层密码；
/// 4. 通过 `ProgressSink::request_password` 请求用户输入。
///
/// RAR 等格式逐个试密需要实际解压条目，因此首层不在后台长时间试错，
/// 直接弹窗；嵌套层在父包密码和密码本都失败后再弹窗。
fn open_with_password_resolution(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
    nested: bool,
) -> Result<(ArchiveInfo, Option<String>)> {
    let open = |password: Option<String>| {
        open_archive(
            path,
            &OpenOptions {
                password,
                codepage: options.codepage,
            },
        )
    };

    let inherited = options
        .password
        .clone()
        .filter(|password| !password.is_empty());

    // 1. 父层/首层已经验证过的密码。
    if let Some(password) = &inherited {
        match open(Some(password.clone())) {
            Ok(info) if !info.encrypted => return Ok((info, inherited.clone())),
            Ok(info) => {
                // 非快速格式（典型是 RAR）：验证密码需要完整解压条目，
                // 几十 GB 的单条目录像会重复跑一遍。直接交给解压后端验证，
                // 密码错误时由上层重新弹窗（嵌套层在外层循环里重试）。
                if !crate::archive::supports_quick_password_test(path) {
                    return Ok((info, inherited.clone()));
                }
                match test_password(path, password) {
                    Ok(true) => return Ok((info, inherited.clone())),
                    Ok(false) => {}
                    Err(EngineError::WrongPassword) | Err(EngineError::PasswordRequired) => {}
                    Err(error) => return Err(error),
                }
            }
            Err(EngineError::PasswordRequired) | Err(EngineError::WrongPassword) => {}
            Err(error) => return Err(error),
        }
    }

    // 2. 空密码：同时确认中间层是否未加密。未加密的中间层必须保留父层密码，
    // 否则更深层的嵌套包会失去继承。
    match open(None) {
        Ok(info) if !info.encrypted => return Ok((info, inherited.clone())),
        Ok(_) => {}
        Err(EngineError::PasswordRequired) | Err(EngineError::WrongPassword) => {}
        Err(error) => return Err(error),
    }

    // 3. 首层只有可快速校验的格式才自动尝试密码本；嵌套层不跳过，
    //    因为嵌套包的密码通常与首层相同，RAR/7z 也应直接尝试。
    if nested || crate::archive::supports_quick_password_test(path) {
        let mut candidates: Vec<String> = Vec::new();
        candidates.push(String::new());
        for password in &options.passwords {
            if !password.is_empty() && !candidates.contains(password) {
                candidates.push(password.clone());
            }
        }
        let total = candidates.len() as u64;
        for (index, candidate) in candidates.iter().enumerate() {
            check_cancelled(sink)?;
            sink.update(&Progress::new(
                Phase::Password,
                index as u64,
                total,
                format!("尝试密码 {}/{}", index + 1, total),
            ));
            match test_password(path, candidate) {
                Ok(true) => {
                    let info = open(Some(candidate.clone()))?;
                    return Ok((info, Some(candidate.clone())));
                }
                Ok(false) => {}
                Err(EngineError::WrongPassword) | Err(EngineError::PasswordRequired) => {}
                Err(error) => return Err(error),
            }
        }
    }

    // 4. 向 UI / CLI 请求密码。
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    for attempt in 1..=5u32 {
        check_cancelled(sink)?;
        let message = if attempt == 1 {
            if nested {
                format!("嵌套压缩包「{name}」需要解压密码")
            } else {
                format!("压缩包「{name}」需要解压密码")
            }
        } else {
            format!("密码错误，请重新输入「{name}」的解压密码")
        };
        sink.update(&Progress::new(
            Phase::Password,
            attempt as u64,
            5,
            message.clone(),
        ));
        let prompt = PasswordPrompt {
            archive: path.to_path_buf(),
            nested,
            attempt,
            message,
        };
        let Some(entered) = sink.request_password(&prompt) else {
            return if sink.is_cancelled() {
                Err(EngineError::Cancelled)
            } else {
                Err(EngineError::PasswordRequired)
            };
        };
        if entered.is_empty() {
            continue;
        }
        if !crate::archive::supports_quick_password_test(path) {
            // 非快速格式把密码交给解压后端验证；这里只确认归档能按该
            // 密码打开（头加密时立即失败，条目加密则真正解压时才校验）。
            match open(Some(entered.clone())) {
                Ok(info) => return Ok((info, Some(entered))),
                Err(EngineError::WrongPassword) | Err(EngineError::PasswordRequired) => {
                    continue;
                }
                Err(error) => return Err(error),
            }
        }
        match test_password(path, &entered) {
            Ok(true) => {
                let info = open(Some(entered.clone()))?;
                return Ok((info, Some(entered)));
            }
            Ok(false) => {}
            Err(EngineError::WrongPassword) | Err(EngineError::PasswordRequired) => {}
            Err(error) => return Err(error),
        }
    }
    Err(EngineError::PasswordRequired)
}

fn extract_inner(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
    remaining_depth: u8,
    visited: &mut HashSet<PathBuf>,
    nested: bool,
) -> Result<ExtractOutcome> {
    if !path.exists() {
        return Err(EngineError::NotFound(path.to_path_buf()));
    }
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited.insert(canonical) {
        return Err(EngineError::Other("检测到嵌套递归".to_string()));
    }
    check_cancelled(sink)?;
    sink.update(&Progress::new(
        Phase::Preparing,
        0,
        0,
        path.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
    ));

    let (info, working_password) = open_with_password_resolution(path, options, sink, nested)?;

    let (dest, strip_prefix) = resolve_destination(path, &info, options, nested);
    std::fs::create_dir_all(crate::paths::to_extended(&dest))?;

    let motw = if options.propagate_motw {
        read_motw(path)
    } else {
        None
    };
    let motw = motw.as_deref();
    let selected = options.selected.as_deref();

    let backend = match info.format {
        ArchiveFormat::Zip | ArchiveFormat::Zipx => crate::zip_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            options.overwrite,
            sink,
            motw,
        )?,
        ArchiveFormat::SevenZ => crate::sevenz_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            sink,
            motw,
        )?,
        ArchiveFormat::Rar => crate::rar_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            options.overwrite,
            sink,
            motw,
        )?,
        ArchiveFormat::Iso => crate::iso_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            options.overwrite,
            sink,
            motw,
        )?,
        ArchiveFormat::Lzh => crate::lzh_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            options.overwrite,
            sink,
            motw,
        )?,
        ArchiveFormat::Zpaq => crate::zpaq_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            working_password.as_deref(),
            options.overwrite,
            sink,
            motw,
        )?,
        ArchiveFormat::Wim | ArchiveFormat::Cab | ArchiveFormat::Arj | ArchiveFormat::Asar => {
            crate::external7z::extract(
                &info.payload_path,
                &info,
                &dest,
                strip_prefix.as_deref(),
                selected,
                working_password.as_deref(),
                options.overwrite,
                sink,
                motw,
            )?
        }
        ArchiveFormat::Tar
        | ArchiveFormat::TarGz
        | ArchiveFormat::TarBz2
        | ArchiveFormat::TarXz
        | ArchiveFormat::TarZst => crate::tar_backend::extract(
            &info.payload_path,
            &info,
            &dest,
            strip_prefix.as_deref(),
            selected,
            sink,
            motw,
        )?,
        ArchiveFormat::Gz | ArchiveFormat::Bz2 | ArchiveFormat::Xz | ArchiveFormat::Zst => {
            crate::tar_backend::extract_single(
                &info.payload_path,
                &info,
                &dest,
                options.overwrite,
                sink,
                motw,
            )?
        }
        other => {
            return Err(EngineError::UnsupportedFormat(format!(
                "{} 暂不支持解压",
                other.label()
            )))
        }
    };

    let mut outcome = ExtractOutcome {
        dest: dest.clone(),
        format: info.format,
        files: backend.files,
        dirs: backend.dirs,
        bytes: backend.bytes,
        nested_archives: 0,
        skipped: backend.skipped,
    };

    let mut amsi_blocked = HashSet::new();
    if options.amsi_scan && !backend.written.is_empty() {
        let total_scan = backend.written.len() as u64;
        let mut warned_unavailable = false;
        for (index, written) in backend.written.iter().enumerate() {
            check_cancelled(sink)?;
            sink.update(&Progress::new(
                Phase::Scanning,
                index as u64,
                total_scan,
                written
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ));
            match crate::amsi::scan_file(written, options.amsi_buffer_kb as u64 * 1024) {
                Ok(crate::amsi::AmsiVerdict::Detected) => {
                    let size = written.metadata().map(|meta| meta.len()).unwrap_or(0);
                    let _ = std::fs::remove_file(crate::paths::to_extended(written));
                    outcome.files = outcome.files.saturating_sub(1);
                    outcome.bytes = outcome.bytes.saturating_sub(size);
                    outcome.skipped.push(format!(
                        "{}（AMSI 检测到恶意内容，已删除）",
                        written.display()
                    ));
                    sink.warn(&format!(
                        "AMSI 检测到恶意内容并已删除：{}",
                        written.display()
                    ));
                    amsi_blocked.insert(written.clone());
                }
                Ok(crate::amsi::AmsiVerdict::Clean) => {}
                Ok(crate::amsi::AmsiVerdict::Unavailable(error)) => {
                    if !warned_unavailable {
                        warned_unavailable = true;
                        sink.warn(&format!("AMSI 扫描不可用：{error}"));
                    }
                }
                Err(error) => {
                    if !warned_unavailable {
                        warned_unavailable = true;
                        sink.warn(&format!("AMSI 扫描失败：{error}"));
                    }
                }
            }
        }
    }

    if remaining_depth > 0 && !backend.written.is_empty() {
        sink.update(&Progress::new(
            Phase::Nested,
            0,
            backend.written.len() as u64,
            "扫描解压产物…".to_string(),
        ));
        const MAX_NESTED_SCAN: usize = 4096;
        let scan_total = backend.written.len().min(MAX_NESTED_SCAN);
        let mut processed = 0u64;
        for (scan_index, written) in backend.written.iter().enumerate() {
            check_cancelled(sink)?;
            if amsi_blocked.contains(written) {
                continue;
            }
            if scan_index >= MAX_NESTED_SCAN {
                sink.warn("解压产物超过 4096 个，已停止嵌套扫描");
                break;
            }
            processed += 1;
            sink.update(&Progress::new(
                Phase::Nested,
                processed,
                scan_total as u64,
                written
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ));
            if sniff::is_protected_container(written) {
                continue;
            }
            if crate::volumes::is_continuation(written).unwrap_or(false) {
                continue;
            }
            let Ok(Some(format)) = crate::archive::probe_archive(written) else {
                continue;
            };
            match format {
                ArchiveFormat::Zip
                | ArchiveFormat::SevenZ
                | ArchiveFormat::Rar
                | ArchiveFormat::Iso
                | ArchiveFormat::Wim
                | ArchiveFormat::Cab
                | ArchiveFormat::Lzh
                | ArchiveFormat::Arj
                | ArchiveFormat::Asar
                | ArchiveFormat::Tar
                | ArchiveFormat::TarGz
                | ArchiveFormat::TarBz2
                | ArchiveFormat::TarXz
                | ArchiveFormat::TarZst
                | ArchiveFormat::Gz
                | ArchiveFormat::Bz2
                | ArchiveFormat::Xz
                | ArchiveFormat::Zst => {}
                _ => continue,
            }
            let nested_options = ExtractOptions {
                mode: ExtractMode::Folder,
                password: working_password.clone(),
                passwords: options.passwords.clone(),
                codepage: options.codepage,
                selected: None,
                overwrite: options.overwrite,
                strip_root: false,
                propagate_motw: options.propagate_motw,
                nested_depth: remaining_depth - 1,
                delete_archive: false,
                amsi_scan: options.amsi_scan,
                amsi_buffer_kb: options.amsi_buffer_kb,
            };
            match extract_nested_with_password_retry(
                written,
                &nested_options,
                sink,
                remaining_depth - 1,
                visited,
            ) {
                Ok(nested) => {
                    outcome.nested_archives += 1 + nested.nested_archives;
                    outcome.files += nested.files;
                    outcome.dirs += nested.dirs;
                    outcome.bytes += nested.bytes;
                    outcome.skipped.extend(nested.skipped);
                }
                Err(EngineError::PasswordRequired) | Err(EngineError::WrongPassword) => {
                    outcome
                        .skipped
                        .push(format!("{}（嵌套包需要密码）", written.display()));
                }
                Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
                Err(err) => {
                    outcome
                        .skipped
                        .push(format!("{}（嵌套解压失败：{err}）", written.display()));
                }
            }
        }
    }

    if options.delete_archive {
        for part in crate::volumes::part_paths(path)? {
            delete_to_recycle(&part)?;
        }
    }

    sink.update(&Progress::new(
        Phase::Finished,
        1,
        1,
        format!(
            "完成 · {} 个文件 · {}",
            outcome.files,
            crate::util::format_size(outcome.bytes)
        ),
    ));
    Ok(outcome)
}

/// 嵌套包进度统一标记为 `Phase::Nested`，UI 才能区分“首层解压”和
/// “嵌套解压”（嵌套百分比会从 0 重新开始，必须给出阶段提示）。
struct NestedProgressSink<'a> {
    inner: &'a dyn ProgressSink,
}

impl ProgressSink for NestedProgressSink<'_> {
    fn update(&self, progress: &Progress) {
        let mut tagged = progress.clone();
        tagged.phase = Phase::Nested;
        self.inner.update(&tagged);
    }

    fn warn(&self, message: &str) {
        self.inner.warn(message);
    }

    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    fn request_password(&self, prompt: &PasswordPrompt) -> Option<String> {
        self.inner.request_password(prompt)
    }
}

/// 嵌套归档解压失败为密码错误时，允许用户重新输入密码并原地重试。
///
/// 非快速格式（RAR 等）不再预先整条解压验证密码，而是直接把继承密码交给
/// 解压后端；密码错误时在这里回退到密码请求，而不是静默跳过嵌套包。
fn extract_nested_with_password_retry(
    path: &Path,
    options: &ExtractOptions,
    sink: &dyn ProgressSink,
    remaining_depth: u8,
    visited: &mut HashSet<PathBuf>,
) -> Result<ExtractOutcome> {
    let mut attempt_options = options.clone();
    let tagged = NestedProgressSink { inner: sink };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());

    for attempt in 1..=5u32 {
        match extract_inner(
            path,
            &attempt_options,
            &tagged,
            remaining_depth,
            visited,
            true,
        ) {
            Err(error) if error.is_password_related() => {
                // 上一次尝试已在 visited 中登记了该路径，重试前移除。
                visited.remove(path);
                if let Ok(canonical) = std::fs::canonicalize(path) {
                    visited.remove(&canonical);
                }
                check_cancelled(sink)?;
                let message = if attempt == 1 {
                    format!("嵌套压缩包「{name}」的密码不正确，请重新输入")
                } else {
                    format!("密码错误，请重新输入「{name}」的密码")
                };
                sink.update(&Progress::new(
                    Phase::Password,
                    attempt as u64,
                    5,
                    message.clone(),
                ));
                let prompt = PasswordPrompt {
                    archive: path.to_path_buf(),
                    nested: true,
                    attempt,
                    message,
                };
                let Some(password) = sink.request_password(&prompt) else {
                    return if sink.is_cancelled() {
                        Err(EngineError::Cancelled)
                    } else {
                        Err(EngineError::PasswordRequired)
                    };
                };
                if password.is_empty() {
                    continue;
                }
                attempt_options.password = Some(password);
                // 不再重复尝试整个密码本，避免大 RAR 每个候选都完整解压。
                attempt_options.passwords.clear();
            }
            other => return other,
        }
    }
    Err(EngineError::PasswordRequired)
}

fn resolve_destination(
    path: &Path,
    info: &ArchiveInfo,
    options: &ExtractOptions,
    nested: bool,
) -> (PathBuf, Option<String>) {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    // 嵌套解压沿用智能判断：单根文件夹直接留在父目录并保留该根，避免
    // `test.zip` 内的 `test/xxx` 变成 `test/test/xxx`。单文件/多根仍包一层
    // 与归档同名的文件夹，避免文件散落在外层目录里。
    let (dest, strip) =
        if nested && matches!(options.mode, ExtractMode::Folder) && single_root(info).is_some() {
            (parent.clone(), None)
        } else {
            match &options.mode {
                ExtractMode::Smart => {
                    let target = smart_target_with_strip(path, info, options.strip_root);
                    let strip = if options.strip_root {
                        target.strip_prefix.clone().or_else(|| single_root(info))
                    } else {
                        target.strip_prefix
                    };
                    (target.dest, strip)
                }
                ExtractMode::Here => {
                    let strip = if options.strip_root {
                        single_root(info)
                    } else {
                        None
                    };
                    (parent.clone(), strip)
                }
                ExtractMode::Folder => {
                    let strip = if options.strip_root {
                        single_root(info)
                    } else {
                        None
                    };
                    (parent.join(archive_stem(path)), strip)
                }
                ExtractMode::Custom(dest) => {
                    let strip = if options.strip_root {
                        single_root(info)
                    } else {
                        None
                    };
                    (dest.clone(), strip)
                }
            }
        };

    let protected = protected_targets(path);
    if targets_collide(info, &dest, strip.as_deref(), &protected) {
        // 目标位置与压缩包/分卷本身重叠：退回不冲突的同名文件夹。
        let base = if protected.contains(&path_key(&dest)) {
            dest.parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        } else {
            dest
        };
        return (unique_path(&base, &archive_stem(path), None), strip);
    }
    (dest, strip)
}

/// 把目录索引展开成包含其下所有条目的索引集合。
pub fn expand_selection(info: &ArchiveInfo, selected: &[usize]) -> HashSet<usize> {
    let mut set: HashSet<usize> = selected.iter().copied().collect();
    let prefixes: Vec<String> = info
        .entries
        .iter()
        .filter(|entry| entry.is_dir && set.contains(&entry.index))
        .map(|entry| format!("{}/", entry.path))
        .collect();
    if prefixes.is_empty() {
        return set;
    }
    for entry in &info.entries {
        if prefixes.iter().any(|prefix| entry.path.starts_with(prefix)) {
            set.insert(entry.index);
        }
    }
    set
}
