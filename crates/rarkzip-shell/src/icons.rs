//! 文件类型图标：把设计稿导出的 `.ico` 落到磁盘，供注册表的 `DefaultIcon` 指向。
//!
//! Windows 的 `DefaultIcon` 只能指向「文件 + 索引」，一个 exe 的图标资源装不下
//! 五十多种格式；所以每种扩展名随身带一枚自己的 `.ico`，注册表直接指向真实文件。
//! 图标按字节编进本 crate，首次注册时解包到 `%LOCALAPPDATA%\RarkZip\icons\`，
//! 之后靠版本戳跳过重写——正常启动只多一次很小的文件读取。
//!
//! 设计约束（`design/file-type-icons.html` 第 06 节）：
//! 一格式一 `.ico`、不塞 exe 资源、按 16/20/24/32/40/48/64/128/256 九档打包、
//! 字标在导出时已转成矢量描边，不依赖用户机器上装了什么字体。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};

/// 图标集合的版本。改了图稿或导出参数就加一，用户下次注册时自动重写。
pub const ICON_SET_VERSION: &str = "3";

struct Asset {
    extension: &'static str,
    bytes: &'static [u8],
}

macro_rules! assets {
    ($($ext:literal),* $(,)?) => {
        &[$(Asset {
            extension: $ext,
            bytes: include_bytes!(concat!("../assets/file-icons/", $ext, ".ico")),
        }),*]
    };
}

/// 与 `design/file-type-icons/export_ico.py` 的 `ICON_MAP` 一一对应。
static ASSETS: &[Asset] = assets![
    "zip", "zipx", "rar", "r00", "7z", "tar", "iso", "img", "isz", "udf", "bin", "001", "i00",
    "gz", "tgz", "bz", "bz2", "tbz", "tbz2", "xz", "txz", "lzma", "tlz", "lz", "br", "zst", "zstd",
    "lz4", "tzst", "uu", "uue", "xxe", "z", "cab", "bh", "alz", "egg", "ace", "arc", "pma", "pea",
    "wim", "swm", "lzh", "lha", "zpaq", "arj", "asar", "jar", "war", "apk", "ipa", "xpi", "deb",
    "aes", "enc",
];

/// 图标落盘目录（当前用户）。
pub fn icons_dir() -> PathBuf {
    rarkzip_engine::data_dir().join("icons")
}

/// 图标落盘目录（所有用户）。写 `HKLM\Software\Classes` 时用这个：
/// 机器级 ProgID 指向当前用户的 `%LOCALAPPDATA%`，别的账户就取不到图标了。
pub fn machine_icons_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join("RarkZip").join("icons")
}

fn asset(extension: &str) -> Option<&'static Asset> {
    ASSETS
        .iter()
        .find(|asset| asset.extension.eq_ignore_ascii_case(extension))
}

/// 扩展名是否有专属图标。
pub fn has_icon(extension: &str) -> bool {
    asset(extension).is_some()
}

/// 扩展名对应图标的落盘路径（不保证文件已存在）。
pub fn icon_path(extension: &str) -> Option<PathBuf> {
    icon_path_in(&icons_dir(), extension)
}

/// 指定目录下，某个扩展名图标的落盘路径。
pub fn icon_path_in(dir: &Path, extension: &str) -> Option<PathBuf> {
    asset(extension).map(|asset| dir.join(format!("{}.ico", asset.extension)))
}

/// 把所有图标解包到 [`icons_dir`]。幂等：版本戳对得上且文件还在就什么都不做。
pub fn ensure_installed() -> Result<()> {
    static DONE: OnceLock<Result<(), String>> = OnceLock::new();
    let outcome =
        DONE.get_or_init(|| install_into(&icons_dir()).map_err(|error| format!("{error:#}")));
    match outcome {
        Ok(()) => Ok(()),
        Err(message) => Err(anyhow::anyhow!(message.clone())),
    }
}

/// 把所有图标解包到 [`machine_icons_dir`]（供 `HKLM` 的 ProgID 引用）。
pub fn ensure_installed_for_all_users() -> Result<()> {
    install_into(&machine_icons_dir())
}

fn install_into(dir: &Path) -> Result<()> {
    let stamp = dir.join("version");
    let fresh = std::fs::read_to_string(&stamp).is_ok_and(|value| value == ICON_SET_VERSION)
        && icon_path_in(dir, ASSETS[0].extension).is_some_and(|path| path.exists());
    if fresh {
        return Ok(());
    }
    std::fs::create_dir_all(dir).with_context(|| format!("无法创建图标目录：{}", dir.display()))?;
    for asset in ASSETS {
        let path = dir.join(format!("{}.ico", asset.extension));
        std::fs::write(&path, asset.bytes)
            .with_context(|| format!("无法写入图标：{}", path.display()))?;
    }
    // 版本戳写失败不算错误：图标已经就位，下次最多多写一遍。
    let _ = std::fs::write(&stamp, ICON_SET_VERSION);
    Ok(())
}

/// `DefaultIcon` 的取值：优先指向本格式自己的 `.ico`，解包失败时退回 exe 资源。
pub(crate) fn default_icon_value(extension: &str, exe: &Path, all_users: bool) -> String {
    let resolved = if all_users {
        ensure_installed_for_all_users()
            .ok()
            .and_then(|()| icon_path_in(&machine_icons_dir(), extension))
    } else {
        ensure_installed().ok().and_then(|()| icon_path(extension))
    };
    if let Some(path) = resolved.filter(|path| path.exists()) {
        let quoted = crate::common::quote_windows_arg_always(&path.to_string_lossy());
        return format!("{quoted},0");
    }
    crate::common::icon_value(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_asset_is_a_real_ico() {
        for asset in ASSETS {
            // ICO 头：reserved=0, type=1, count>0
            assert!(asset.bytes.len() > 6, "{} 图标过短", asset.extension);
            assert_eq!(
                &asset.bytes[..4],
                &[0, 0, 1, 0],
                "{} 不是 ICO",
                asset.extension
            );
            let count = u16::from_le_bytes([asset.bytes[4], asset.bytes[5]]);
            assert!(count >= 7, "{} 只有 {count} 帧", asset.extension);
        }
    }

    #[test]
    fn icon_lookup_ignores_case_and_leading_dot() {
        assert!(has_icon("zip"));
        assert!(has_icon("ZIP"));
        assert!(!has_icon("unknown"));
        assert!(icon_path("7z").is_some_and(|path| path.ends_with("7z.ico")));
    }

    #[test]
    fn assets_are_unique() {
        let mut names: Vec<&str> = ASSETS.iter().map(|asset| asset.extension).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn default_icon_points_at_the_format_file() {
        ensure_installed().expect("解包图标");
        let value = default_icon_value("zip", Path::new(r"C:\RarkZip\rarkzip.exe"), false);
        let expected = icon_path("zip").expect("zip 有图标");
        assert!(
            value.starts_with(&format!("\"{}\",0", expected.display())),
            "DefaultIcon = {value}"
        );
        assert!(expected.exists(), "{} 没有落盘", expected.display());

        // 没有专属图标的扩展名退回 exe 资源，不能写出一个不存在的路径。
        let fallback =
            default_icon_value("not-a-format", Path::new(r"C:\RarkZip\rarkzip.exe"), false);
        assert_eq!(fallback, r#""C:\RarkZip\rarkzip.exe",0"#);
    }

    /// 资源管理器读 `DefaultIcon` 走的就是 `LoadImage`。这里用同一套 API 把每枚
    /// 图标在 16 与 32 像素下真加载一遍——PNG 帧写错、帧尺寸不全都会在这里炸。
    #[cfg(windows)]
    #[test]
    fn shell_api_can_load_every_icon() {
        use std::os::windows::ffi::OsStrExt;

        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyIcon, LoadImageW, HICON, IMAGE_ICON, LR_LOADFROMFILE,
        };

        ensure_installed().expect("解包图标");
        for asset in ASSETS {
            let path = icon_path(asset.extension).expect("有图标");
            let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
            wide.push(0);
            for size in [16, 32] {
                let handle = unsafe {
                    LoadImageW(
                        None,
                        PCWSTR(wide.as_ptr()),
                        IMAGE_ICON,
                        size,
                        size,
                        LR_LOADFROMFILE,
                    )
                };
                let handle = handle.unwrap_or_else(|error| {
                    panic!("{} 在 {size}px 下加载失败：{error}", asset.extension)
                });
                unsafe {
                    let _ = DestroyIcon(HICON(handle.0));
                }
            }
        }
    }
}
