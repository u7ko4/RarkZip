//! Windows 注册表实现。
//!
//! 所有键都相对于 `HKCU\Software\Classes` 或 `HKLM\Software\Classes`，
//! 这样安装、卸载与关联逻辑可以共享同一套相对路径。

use std::io;
use std::path::Path;

use anyhow::{bail, Context, Result};
use winreg::enums::KEY_ALL_ACCESS;
use winreg::{RegKey, HKCU, HKLM};

use crate::common::{
    archive_applies_to, association_label, build_command, classify_association,
    enabled_compress_verbs, enabled_empty_verbs, enabled_extract_verbs, extension_key, icon_value,
    non_archive_applies_to, normalize_extension, prog_id, VerbSpec, CLASSES_PATH,
    DIRECTORY_BACKGROUND_SHELL_PATH, DIRECTORY_SHELL_PATH, FILE_SHELL_PATH, RARKZIP_PREFIX,
    VERB_HASH, VERB_HASH_ARCHIVE,
};
use crate::{icons, AssociationStatus, ShellOptions, ShellScope};

/// 关联图标换新后让资源管理器重读 `DefaultIcon`。
///
/// 不做这一步，已缓存的文件图标会一直是旧的，用户会以为「没生效」。
/// 一次广播要重扫所有关联，所以调用方应在整批注册完成后只调一次。
pub(crate) fn notify_associations_changed() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

pub(crate) fn install(options: &ShellOptions) -> Result<()> {
    validate_exe(&options.exe)?;
    let root = classes_root(options.scope);
    let hive = hive_name(options.scope);
    let (classes, _) = root.create_subkey(CLASSES_PATH).with_context(|| {
        format!("无法写入 {hive}\\{CLASSES_PATH}（LocalMachine 需要管理员权限）")
    })?;
    // 多选动态菜单需要同目录的 COM 右键扩展；DLL 不存在时退回静态 Player 菜单。
    let dll = options
        .exe
        .parent()
        .map(|parent| parent.join("rarkzip_shell.dll"));
    let com_menu = dll
        .as_deref()
        .is_some_and(|dll| dll.exists() && crate::context_menu::register_context_menu(dll).is_ok());
    install_in(&classes, options, com_menu)
}

fn install_in(classes: &RegKey, options: &ShellOptions, com_menu: bool) -> Result<()> {
    let icon = (!options.hide_icon).then(|| icon_value(&options.exe));
    let archive_extensions: Vec<String> = options
        .archive_extensions
        .iter()
        .filter_map(|extension| normalize_extension(extension))
        .collect();
    let non_archive = non_archive_applies_to(&archive_extensions);
    let archive = archive_applies_to(&archive_extensions);

    // 先清掉旧版本按扩展名挂载的菜单，统一改为 *\shell + AppliesTo。
    clean_extension_shells(classes)?;

    let (file_shell, _) = classes
        .create_subkey(FILE_SHELL_PATH)
        .with_context(|| format!("无法创建注册表项：{FILE_SHELL_PATH}"))?;
    delete_prefixed_subkeys(&file_shell, RARKZIP_PREFIX)?;

    let (directory_shell, _) = classes
        .create_subkey(DIRECTORY_SHELL_PATH)
        .with_context(|| format!("无法创建注册表项：{DIRECTORY_SHELL_PATH}"))?;
    delete_prefixed_subkeys(&directory_shell, RARKZIP_PREFIX)?;

    if !com_menu {
        // DLL 不存在时退回静态菜单，保证基本可用；动态排序/名称由静态动词提供。
        let mut extract = enabled_extract_verbs(options);
        let mut file_compress = enabled_compress_verbs(options);
        if options.hash_menu {
            extract.push(&VERB_HASH_ARCHIVE);
            if !options.extract_any_file {
                file_compress.push(&VERB_HASH);
            }
        }
        let directory_compress = enabled_compress_verbs(options);
        if options.extract_any_file {
            // 单一菜单覆盖所有文件类型：解压动作在前，压缩动作在后。
            let combined: Vec<&VerbSpec> = extract
                .iter()
                .copied()
                .chain(file_compress.iter().copied())
                .collect();
            install_verbs(
                &file_shell,
                &combined,
                &options.exe,
                icon.as_deref(),
                options.cascade,
                None,
                false,
                "RarkZip.Menu",
            )?;
        } else {
            install_verbs(
                &file_shell,
                &file_compress,
                &options.exe,
                icon.as_deref(),
                options.cascade,
                non_archive.as_deref(),
                false,
                "RarkZip.CompressMenu",
            )?;
            if archive.is_some() {
                install_verbs(
                    &file_shell,
                    &extract,
                    &options.exe,
                    icon.as_deref(),
                    options.cascade,
                    archive.as_deref(),
                    false,
                    "RarkZip.ArchiveMenu",
                )?;
            }
        }
        install_verbs(
            &directory_shell,
            &directory_compress,
            &options.exe,
            icon.as_deref(),
            options.cascade,
            None,
            false,
            "RarkZip.Menu",
        )?;
    }

    // 空白处菜单保持静态，只在背景菜单提供独立命令。
    let (background_shell, _) = classes
        .create_subkey(DIRECTORY_BACKGROUND_SHELL_PATH)
        .with_context(|| format!("无法创建注册表项：{DIRECTORY_BACKGROUND_SHELL_PATH}"))?;
    delete_prefixed_subkeys(&background_shell, RARKZIP_PREFIX)?;
    install_verbs(
        &background_shell,
        &enabled_empty_verbs(options),
        &options.exe,
        icon.as_deref(),
        options.cascade,
        None,
        false,
        "RarkZip.Menu",
    )?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn install_verbs(
    parent: &RegKey,
    verbs: &[&VerbSpec],
    exe: &Path,
    icon: Option<&str>,
    cascade: bool,
    applies_to: Option<&str>,
    single_select: bool,
    menu_key: &str,
) -> Result<()> {
    if verbs.is_empty() {
        return Ok(());
    }
    if cascade {
        let (menu, _) = parent
            .create_subkey(menu_key)
            .with_context(|| "无法创建 RarkZip 级联菜单")?;
        menu.set_value("MUIVerb", &"RarkZip (&N)")
            .with_context(|| "无法写入 RarkZip 级联菜单标题")?;
        // 空 SubCommands 是 Win7+ 静态级联菜单的开关；仅有 shell 子键不会自动展开。
        menu.set_value("SubCommands", &"")
            .with_context(|| "无法写入 RarkZip 级联菜单 SubCommands")?;
        menu.set_value(
            "MultiSelectModel",
            &if single_select { "Single" } else { "Player" },
        )
        .with_context(|| "无法写入 RarkZip 级联菜单多选模式")?;
        if let Some(applies_to) = applies_to {
            menu.set_value("AppliesTo", &applies_to)
                .with_context(|| "无法写入 RarkZip 级联菜单 AppliesTo")?;
        }
        if let Some(icon) = icon {
            menu.set_value("Icon", &icon)
                .with_context(|| "无法写入 RarkZip 级联菜单图标")?;
        }
        let (submenu, _) = menu
            .create_subkey("shell")
            .with_context(|| "无法创建 RarkZip 级联子菜单")?;
        for spec in verbs {
            let model = if single_select {
                Some("Single")
            } else {
                spec.multi_select
            };
            create_verb(&submenu, spec, exe, icon, model, None)?;
        }
    } else {
        for spec in verbs {
            let model = if single_select {
                Some("Single")
            } else {
                spec.multi_select
            };
            create_verb(parent, spec, exe, icon, model, applies_to)?;
        }
    }
    Ok(())
}

fn create_verb(
    parent: &RegKey,
    spec: &VerbSpec,
    exe: &Path,
    icon: Option<&str>,
    multi_select: Option<&str>,
    applies_to: Option<&str>,
) -> Result<()> {
    let (verb, _) = parent
        .create_subkey(spec.key)
        .with_context(|| format!("无法创建右键菜单项：{}", spec.key))?;
    verb.set_value("MUIVerb", &spec.label)
        .with_context(|| format!("无法写入 MUIVerb：{}", spec.key))?;
    if let Some(icon) = icon {
        verb.set_value("Icon", &icon)
            .with_context(|| format!("无法写入 Icon：{}", spec.key))?;
    }
    if let Some(model) = multi_select {
        verb.set_value("MultiSelectModel", &model)
            .with_context(|| format!("无法写入 MultiSelectModel：{}", spec.key))?;
    }
    if let Some(applies_to) = applies_to {
        verb.set_value("AppliesTo", &applies_to)
            .with_context(|| format!("无法写入 AppliesTo：{}", spec.key))?;
    }
    let (command, _) = verb
        .create_subkey("command")
        .with_context(|| format!("无法创建 command 项：{}", spec.key))?;
    command
        .set_value("", &build_command(exe, spec.args))
        .with_context(|| format!("无法写入命令行：{}", spec.key))?;
    Ok(())
}

pub(crate) fn uninstall(scope: ShellScope) -> Result<()> {
    uninstall_in(scope, false)
}

/// 只摘掉右键菜单动词，保留文件关联（ProgID、`DefaultIcon`、扩展名默认值）。
///
/// 「禁用右键菜单」在界面上的承诺就是「文件关联仍然保留」；早期实现直接调用
/// 完整卸载，把 `RarkZip.<ext>` 与 `OpenWithProgids` 一起删了，关联连同按格式
/// 区分的图标一起消失。
pub(crate) fn uninstall_context_menu(scope: ShellScope) -> Result<()> {
    uninstall_in(scope, true)
}

fn uninstall_in(scope: ShellScope, keep_associations: bool) -> Result<()> {
    let root = classes_root(scope);
    let hive = hive_name(scope);
    let classes = match root.open_subkey_with_flags(CLASSES_PATH, KEY_ALL_ACCESS) {
        Ok(key) => key,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).with_context(|| {
                format!("无法打开 {hive}\\{CLASSES_PATH}（LocalMachine 需要管理员权限）")
            });
        }
    };
    uninstall_in_key(&classes, keep_associations)
}

fn uninstall_in_key(classes: &RegKey, keep_associations: bool) -> Result<()> {
    let _ = crate::context_menu::unregister_context_menu();
    for path in [
        FILE_SHELL_PATH,
        DIRECTORY_SHELL_PATH,
        DIRECTORY_BACKGROUND_SHELL_PATH,
    ] {
        if let Some(shell) = open_optional(classes, path)? {
            delete_prefixed_subkeys(&shell, RARKZIP_PREFIX)?;
        }
    }

    // 各压缩包扩展名下的专门菜单。
    clean_extension_shells(classes)?;

    if keep_associations {
        return Ok(());
    }

    // ProgID：Software\Classes\RarkZip.<ext>
    clean_extension_defaults(classes)?;
    delete_prefixed_subkeys(classes, RARKZIP_PREFIX)?;
    // OpenWithProgids 中的 RarkZip.<ext> 值。
    clean_open_with_progids(classes)
}

/// 清理所有 `.ext\shell` 下的 RarkZip 动词，包括已从关联列表移除的扩展名。
fn clean_extension_shells(classes: &RegKey) -> Result<()> {
    let mut extensions = Vec::new();
    for item in classes.enum_keys() {
        let name = item.context("枚举文件扩展名注册表项失败")?;
        if name.starts_with('.') {
            extensions.push(name);
        }
    }

    for extension in extensions {
        let path = format!("{extension}\\shell");
        if let Some(shell) = open_optional(classes, &path)? {
            delete_prefixed_subkeys(&shell, RARKZIP_PREFIX)?;
        }
    }
    Ok(())
}

/// 把所有指向 `RarkZip.<ext>` 的扩展名默认值清掉。
///
/// 漏掉这一步，卸载后会留下 `.<ext>` → 已被删除的 ProgID 的悬空指向，
/// 资源管理器显示空白图标。
fn clean_extension_defaults(classes: &RegKey) -> Result<()> {
    let mut extensions = Vec::new();
    for item in classes.enum_keys() {
        let name = item.context("枚举文件扩展名注册表项失败")?;
        if name.starts_with('.') {
            extensions.push(name);
        }
    }

    for extension in extensions {
        clear_default_prog_id(classes, extension.trim_start_matches('.'))?;
    }
    Ok(())
}

fn clear_default_prog_id(classes: &RegKey, extension: &str) -> Result<()> {
    let path = extension_key(extension);
    let Some(key) = open_optional(classes, &path)? else {
        return Ok(());
    };
    let current: Option<String> = key.get_value("").ok();
    if !current
        .as_deref()
        .is_some_and(|value| value.starts_with(RARKZIP_PREFIX))
    {
        return Ok(());
    }
    match key.delete_value("") {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(err).with_context(|| format!("无法清除扩展名默认 ProgID：{path}"));
        }
    }
    drop(key);
    delete_key_if_empty(classes, &path)
}

fn open_optional(parent: &RegKey, path: &str) -> Result<Option<RegKey>> {
    match parent.open_subkey_with_flags(path, KEY_ALL_ACCESS) {
        Ok(key) => Ok(Some(key)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).with_context(|| format!("无法打开注册表项：{path}")),
    }
}

fn delete_prefixed_subkeys(parent: &RegKey, prefix: &str) -> Result<()> {
    let mut names = Vec::new();
    for item in parent.enum_keys() {
        let name = item.context("枚举注册表子项失败")?;
        if name.starts_with(prefix) {
            names.push(name);
        }
    }

    for name in names {
        match parent.delete_subkey_all(&name) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err).with_context(|| format!("无法删除注册表项：{name}"));
            }
        }
    }
    Ok(())
}

fn clean_open_with_progids(classes: &RegKey) -> Result<()> {
    let mut extensions = Vec::new();
    for item in classes.enum_keys() {
        let name = item.context("枚举文件扩展名注册表项失败")?;
        if name.starts_with('.') {
            extensions.push(name);
        }
    }

    for extension in extensions {
        let path = format!("{extension}\\OpenWithProgids");
        let Some(open_with) = open_optional(classes, &path)? else {
            continue;
        };

        let mut values = Vec::new();
        for item in open_with.enum_values() {
            let (name, _) = item.context("枚举 OpenWithProgids 值失败")?;
            if name.starts_with(RARKZIP_PREFIX) {
                values.push(name);
            }
        }
        if values.is_empty() {
            continue;
        }
        for value in values {
            match open_with.delete_value(&value) {
                Ok(()) => {}
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => {
                    return Err(err)
                        .with_context(|| format!("无法删除 OpenWithProgids 值：{value}"));
                }
            }
        }
        drop(open_with);

        // 只清理刚刚移除了 RarkZip 值、且已经为空的项，避免影响其他应用。
        delete_key_if_empty(classes, &path)?;
        delete_key_if_empty(classes, &extension)?;
    }
    Ok(())
}

fn delete_key_if_empty(parent: &RegKey, path: &str) -> Result<()> {
    let Some(key) = open_optional(parent, path)? else {
        return Ok(());
    };
    let is_empty = key.enum_values().next().is_none() && key.enum_keys().next().is_none();
    drop(key);
    if !is_empty {
        return Ok(());
    }
    match parent.delete_subkey_all(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).with_context(|| format!("无法删除空注册表项：{path}")),
    }
}

pub(crate) fn is_installed(scope: ShellScope) -> bool {
    let root = classes_root(scope);
    let Ok(classes) = root.open_subkey(CLASSES_PATH) else {
        return false;
    };
    is_installed_in(&classes)
}

fn is_installed_in(classes: &RegKey) -> bool {
    if classes
        .open_subkey(r"*\shellex\ContextMenuHandlers\RarkZip")
        .is_ok()
    {
        return true;
    }
    for path in [
        FILE_SHELL_PATH,
        DIRECTORY_SHELL_PATH,
        DIRECTORY_BACKGROUND_SHELL_PATH,
    ] {
        let Ok(shell) = classes.open_subkey(path) else {
            continue;
        };
        if shell
            .enum_keys()
            .flatten()
            .any(|name| name.starts_with(RARKZIP_PREFIX))
        {
            return true;
        }
    }

    for item in classes.enum_keys().flatten() {
        if !item.starts_with('.') {
            continue;
        }
        let Ok(shell) = classes.open_subkey(format!("{item}\\shell")) else {
            continue;
        };
        if shell
            .enum_keys()
            .flatten()
            .any(|name| name.starts_with(RARKZIP_PREFIX))
        {
            return true;
        }
    }
    false
}

pub(crate) fn register_association_with_action(
    scope: ShellScope,
    extension: &str,
    exe: &Path,
    action: &str,
    folder: &str,
) -> Result<()> {
    let extension =
        normalize_extension(extension).with_context(|| format!("不支持的扩展名：{extension}"))?;
    validate_exe(exe)?;

    let root = classes_root(scope);
    let hive = hive_name(scope);
    let (classes, _) = root.create_subkey(CLASSES_PATH).with_context(|| {
        format!("无法写入 {hive}\\{CLASSES_PATH}（LocalMachine 需要管理员权限）")
    })?;

    let our_prog_id = prog_id(&extension);
    let (prog_key, _) = classes
        .create_subkey(&our_prog_id)
        .with_context(|| format!("无法创建 ProgID：{our_prog_id}"))?;
    prog_key
        .set_value("", &association_label(&extension))
        .with_context(|| format!("无法写入 ProgID 描述：{our_prog_id}"))?;
    // 每格式一枚 .ico，资源管理器按扩展名显示各自的图标；取不到时退回 exe 图标。
    // 必须是子键 `DefaultIcon` 的默认值：写成同名“值”Windows 完全不看，找不到
    // DefaultIcon 时 Explorer 会拿 `shell\open\command` 里的 exe 图标顶替，
    // 于是所有文件都显示成应用的图标。
    let _ = prog_key.delete_value("DefaultIcon");
    let (icon_key, _) = prog_key
        .create_subkey("DefaultIcon")
        .with_context(|| format!("无法创建 DefaultIcon：{our_prog_id}"))?;
    let all_users = matches!(scope, ShellScope::LocalMachine);
    icon_key
        .set_value("", &icons::default_icon_value(&extension, exe, all_users))
        .with_context(|| format!("无法写入 DefaultIcon：{our_prog_id}"))?;
    drop(icon_key);

    let (open_key, _) = prog_key
        .create_subkey(r"shell\open")
        .with_context(|| format!("无法创建 shell\\open：{our_prog_id}"))?;
    let (command_key, _) = open_key
        .create_subkey("command")
        .with_context(|| format!("无法创建 command：{our_prog_id}"))?;
    command_key
        .set_value("", &association_command(exe, action, folder))
        .with_context(|| format!("无法写入打开命令：{our_prog_id}"))?;

    let extension_key_name = extension_key(&extension);
    let (extension_reg_key, _) = classes
        .create_subkey(&extension_key_name)
        .with_context(|| format!("无法创建扩展名项：{extension_key_name}"))?;
    // 资源管理器显示的文件图标取自「这个扩展名解析到的 ProgID」的 DefaultIcon。
    // 只把自己挂进 OpenWithProgids 只是多一个候选，图标仍然是别的程序的；必须同时
    // 把扩展名自己的默认 ProgID 指过来，图标与双击动作才会一起落到 RarkZip 上。
    extension_reg_key
        .set_value("", &our_prog_id)
        .with_context(|| format!("无法写入扩展名默认 ProgID：{extension_key_name}"))?;

    let (open_with, _) = extension_reg_key
        .create_subkey("OpenWithProgids")
        .with_context(|| format!("无法创建 OpenWithProgids：{extension_key_name}"))?;
    open_with
        .set_value(&our_prog_id, &String::new())
        .with_context(|| format!("无法写入 OpenWithProgids：{our_prog_id}"))?;
    prune_dangling_appx(&open_with)?;
    drop(open_with);
    drop(extension_reg_key);

    // 用户在「默认应用」里点过的结果记在 UserChoice 里，优先级高于扩展名默认值，
    // 且带哈希签名、程序无法伪造。整项删掉后资源管理器回落到刚写好的默认 ProgID。
    clear_user_choice(&extension, &our_prog_id);

    Ok(())
}

/// 清掉把本扩展名指向别处的 `UserChoice`。
///
/// `UserChoice\ProgId` 由 Windows 加签名保护，写入会直接被判定为篡改；删除整项
/// 是允许的，删除后系统回落到 `Software\Classes\.<ext>` 的默认值。已经指向我们
/// 自己时不动，免得平白让 Explorer 重扫。
fn clear_user_choice(extension: &str, our_prog_id: &str) {
    let path = format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{}",
        extension_key(extension)
    );
    let Ok(file_ext) = HKCU.open_subkey_with_flags(&path, KEY_ALL_ACCESS) else {
        return;
    };
    let Ok(user_choice) = file_ext.open_subkey("UserChoice") else {
        return;
    };
    let current: Option<String> = user_choice.get_value("ProgId").ok();
    drop(user_choice);
    if current
        .as_deref()
        .is_some_and(|value| value.eq_ignore_ascii_case(our_prog_id))
    {
        return;
    }
    // 删不掉（被 Explorer 占用）不算失败：扩展名默认值已经写好，只是暂时被盖住。
    let _ = file_ext.delete_subkey("UserChoice");
}

/// 清掉 `OpenWithProgids` 里指向已卸载应用的 `AppX…` 残值。
///
/// 打包应用（MSIX）卸载后，Explorer 不一定会把它写进扩展名的 ProgID 值删掉。
/// 系统看到这种没有主键的 `AppX…` 条目后，会把整个扩展名的处理程序判定为
/// 「由打包应用接管」，于是类型名退化成 ProgID 字符串、图标退化成通用白纸——
/// 我们在 `Software\Classes` 里写得再对也没人看。只删 ProgramId 键已不存在、
/// 且以 `AppX` 开头的条目，不碰其他应用的候选。
fn prune_dangling_appx(open_with: &RegKey) -> Result<()> {
    let mut dangling = Vec::new();
    for item in open_with.enum_values() {
        let (name, _) = item.context("枚举 OpenWithProgids 值失败")?;
        if !name.to_ascii_lowercase().starts_with("appx") {
            continue;
        }
        let path = format!("{CLASSES_PATH}\\{name}");
        if HKCU.open_subkey(&path).is_err() && HKLM.open_subkey(&path).is_err() {
            dangling.push(name);
        }
    }

    for name in dangling {
        match open_with.delete_value(&name) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("无法删除悬空的 OpenWithProgids 值：{name}"));
            }
        }
    }
    Ok(())
}

fn association_command(exe: &Path, action: &str, folder: &str) -> String {
    match action {
        "smart" => build_command(exe, &["--cli", "x", "%1"]),
        "folder" => build_command(exe, &["--cli", "x", "%1", "--folder"]),
        "custom" if !folder.trim().is_empty() => {
            build_command(exe, &["--cli", "x", "%1", "-o", folder])
        }
        _ => build_command(exe, &["--gui", "%1"]),
    }
}

pub(crate) fn unregister_association(scope: ShellScope, extension: &str) -> Result<()> {
    let extension =
        normalize_extension(extension).with_context(|| format!("不支持的扩展名：{extension}"))?;
    let root = classes_root(scope);
    let hive = hive_name(scope);
    let classes = match root.open_subkey_with_flags(CLASSES_PATH, KEY_ALL_ACCESS) {
        Ok(key) => key,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).with_context(|| {
                format!("无法打开 {hive}\\{CLASSES_PATH}（LocalMachine 需要管理员权限）")
            });
        }
    };

    let our_prog_id = prog_id(&extension);
    // 先松开扩展名的默认指向，再删 ProgID，否则会留下悬空的 `.<ext>` 默认值。
    clear_default_prog_id(&classes, &extension)?;
    match classes.delete_subkey_all(&our_prog_id) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(err).with_context(|| format!("无法删除 ProgID：{our_prog_id}"));
        }
    }

    let path = format!("{}\\OpenWithProgids", extension_key(&extension));
    if let Some(open_with) = open_optional(&classes, &path)? {
        match open_with.delete_value(&our_prog_id) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err)
                    .with_context(|| format!("无法删除 OpenWithProgids：{our_prog_id}"));
            }
        }
        drop(open_with);
        delete_key_if_empty(&classes, &path)?;
        delete_key_if_empty(&classes, &extension_key(&extension))?;
    }
    Ok(())
}

pub(crate) fn is_association_registered(scope: ShellScope, extension: &str) -> bool {
    let Some(extension) = normalize_extension(extension) else {
        return false;
    };
    let root = classes_root(scope);
    let Ok(classes) = root.open_subkey(CLASSES_PATH) else {
        return false;
    };
    classes.open_subkey(prog_id(&extension)).is_ok()
}

pub(crate) fn association_status(scope: ShellScope, extension: &str) -> AssociationStatus {
    let Some(extension) = normalize_extension(extension) else {
        return AssociationStatus::None;
    };
    let our_prog_id = prog_id(&extension);

    // UserChoice 由 Windows 保护，只读取、不写入。
    if let Some(current) = user_choice_prog_id(&extension) {
        return classify_association(&current, &our_prog_id);
    }

    // scope 优先，再回退到另一套注册表配置单元。
    let primary = classes_root(scope);
    let secondary = other_root(scope);
    if let Some(current) =
        default_prog_id(primary, &extension).or_else(|| default_prog_id(secondary, &extension))
    {
        return classify_association(&current, &our_prog_id);
    }

    if open_with_registered(primary, &extension, &our_prog_id)
        || open_with_registered(secondary, &extension, &our_prog_id)
    {
        AssociationStatus::RarkZip
    } else {
        AssociationStatus::None
    }
}

fn user_choice_prog_id(extension: &str) -> Option<String> {
    let path = format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{}\UserChoice",
        extension_key(extension)
    );
    let key = HKCU.open_subkey(path).ok()?;
    non_empty_value(&key, "ProgId")
}

fn default_prog_id(root: &RegKey, extension: &str) -> Option<String> {
    let path = format!("{CLASSES_PATH}\\{}", extension_key(extension));
    let key = root.open_subkey(path).ok()?;
    non_empty_value(&key, "")
}

fn non_empty_value(key: &RegKey, name: &str) -> Option<String> {
    let value: String = key.get_value(name).ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn open_with_registered(root: &RegKey, extension: &str, our_prog_id: &str) -> bool {
    let path = format!(
        "{CLASSES_PATH}\\{}\\OpenWithProgids",
        extension_key(extension)
    );
    root.open_subkey(path)
        .ok()
        .is_some_and(|key| key.get_raw_value(our_prog_id).is_ok())
}

fn classes_root(scope: ShellScope) -> &'static RegKey {
    match scope {
        ShellScope::CurrentUser => HKCU,
        ShellScope::LocalMachine => HKLM,
    }
}

fn other_root(scope: ShellScope) -> &'static RegKey {
    match scope {
        ShellScope::CurrentUser => HKLM,
        ShellScope::LocalMachine => HKCU,
    }
}

fn hive_name(scope: ShellScope) -> &'static str {
    match scope {
        ShellScope::CurrentUser => "HKCU",
        ShellScope::LocalMachine => "HKLM",
    }
}

fn validate_exe(exe: &Path) -> Result<()> {
    if exe.as_os_str().is_empty() {
        bail!("可执行文件路径为空");
    }
    if !exe.is_absolute() {
        bail!("可执行文件路径必须是绝对路径：{}", exe.display());
    }
    Ok(())
}
