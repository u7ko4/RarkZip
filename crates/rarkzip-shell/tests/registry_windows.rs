//! 手动运行的真实注册表集成测试。
//!
//! 该测试会短暂写入当前用户的 `HKCU\Software\Classes`，因此默认标记为
//! `#[ignore]`。若检测到已有 RarkZip 右键菜单，则直接跳过，避免覆盖用户配置。
//! 运行方式：
//!
//! ```text
//! cargo test -p rarkzip-shell --test registry_windows -- --ignored --nocapture
//! ```

#![cfg(windows)]

use std::process;

use rarkzip_shell::{
    association_status, install, is_association_registered, is_installed, register_association,
    register_association_with_action, uninstall, unregister_association, AssociationStatus,
    ShellOptions, ShellScope,
};

struct Cleanup;

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = uninstall(ShellScope::CurrentUser);
    }
}

#[test]
#[ignore = "写入 HKCU\\Software\\Classes，需在 Windows 测试机上手动运行"]
fn install_register_and_uninstall_roundtrip() {
    if is_installed(ShellScope::CurrentUser) {
        eprintln!("跳过：当前用户已安装 RarkZip 右键菜单，避免破坏现有配置");
        return;
    }

    let exe = std::env::current_exe().expect("测试可执行文件路径");
    let pid = process::id();
    let extension = format!("rarkzipshelltest{pid}");

    let options = ShellOptions {
        exe: exe.clone(),
        scope: ShellScope::CurrentUser,
        archive_extensions: vec![extension.clone()],
        extract_verbs: vec!["open".into(), "here".into(), "test".into()],
        compress_verbs: vec!["zip".into(), "gui".into()],
        empty_verbs: vec!["open".into(), "new".into()],
        cascade: true,
        hide_icon: true,
        ..Default::default()
    };

    let _cleanup = Cleanup;

    install(&options).expect("安装右键菜单");
    assert!(is_installed(ShellScope::CurrentUser));

    register_association(ShellScope::CurrentUser, &extension, &exe).expect("注册文件关联");
    assert!(is_association_registered(
        ShellScope::CurrentUser,
        &extension
    ));
    assert_eq!(
        association_status(ShellScope::CurrentUser, &extension),
        AssociationStatus::RarkZip
    );

    register_association_with_action(ShellScope::CurrentUser, &extension, &exe, "smart", "")
        .expect("更新双击动作");
    assert!(is_association_registered(
        ShellScope::CurrentUser,
        &extension
    ));

    // 「禁用右键菜单」只摘动词，文件关联（ProgID + 图标）必须留着。
    rarkzip_shell::uninstall_context_menu(ShellScope::CurrentUser).expect("只卸载右键菜单");
    assert!(!is_installed(ShellScope::CurrentUser));
    assert!(
        is_association_registered(ShellScope::CurrentUser, &extension),
        "禁用右键菜单后文件关联被连带删除了"
    );
    assert_eq!(
        association_status(ShellScope::CurrentUser, &extension),
        AssociationStatus::RarkZip
    );

    unregister_association(ShellScope::CurrentUser, &extension).expect("移除文件关联");
    assert!(!is_association_registered(
        ShellScope::CurrentUser,
        &extension
    ));
    assert_eq!(
        association_status(ShellScope::CurrentUser, &extension),
        AssociationStatus::None
    );

    uninstall(ShellScope::CurrentUser).expect("卸载");
    assert!(!is_installed(ShellScope::CurrentUser));
}

/// 打包应用卸载后会把 `AppX…` 候选留在扩展名下，系统据此认定该类型由打包应用
/// 接管，类型名和图标都会退化。注册时应当把这种悬空条目清掉。
#[test]
#[ignore = "写入 HKCU\\Software\\Classes，需在 Windows 测试机上手动运行"]
fn register_prunes_dangling_appx_candidates() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let exe = std::env::current_exe().expect("测试可执行文件路径");
    let pid = process::id();
    let extension = format!("rarkzipappxtest{pid}");
    let stale = "AppX00000000000000000000000000000000";

    let classes = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Classes", winreg::enums::KEY_ALL_ACCESS)
        .expect("打开 HKCU\\Software\\Classes");
    let (open_with, _) = classes
        .create_subkey(format!(".{extension}\\OpenWithProgids"))
        .expect("预置 OpenWithProgids");
    open_with
        .set_value(stale, &String::new())
        .expect("写入悬空值");
    drop(open_with);

    register_association(ShellScope::CurrentUser, &extension, &exe).expect("注册文件关联");
    let open_with = classes
        .open_subkey(format!(".{extension}\\OpenWithProgids"))
        .expect("读取 OpenWithProgids");
    assert!(
        open_with.get_raw_value(stale).is_err(),
        "悬空的 AppX 候选没有被清掉"
    );
    drop(open_with);

    unregister_association(ShellScope::CurrentUser, &extension).expect("清理文件关联");
}

/// 验证「按格式区分的图标」这条链路真的通：注册一个扩展名后，让 Shell 自己
/// 解析一枚文件的类型名与图标。类型名来自 ProgID 的描述，能返回 `RarkZip ...`
/// 就说明扩展名已经解析到我们写的 ProgID，图标的 `DefaultIcon` 自然也是我们的。
///
/// 用 `.xxe`（极冷门，RarkZip 有专属图标）避免影响用户的常用格式。
#[test]
#[ignore = "写入 HKCU\\Software\\Classes，需在 Windows 测试机上手动运行"]
fn registered_extension_resolves_to_our_shell_entry() {
    use std::os::windows::ffi::OsStrExt;

    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_TYPENAME};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

    let exe = std::env::current_exe().expect("测试可执行文件路径");
    let extension = "xxe";

    register_association(ShellScope::CurrentUser, extension, &exe).expect("注册文件关联");

    let dir = tempfile::tempdir().expect("临时目录");
    let sample = dir.path().join(format!("sample.{extension}"));
    std::fs::write(&sample, b"x").expect("写样本文件");

    let mut wide: Vec<u16> = sample.as_os_str().encode_wide().collect();
    wide.push(0);

    let mut info = SHFILEINFOW::default();
    let flags = SHGFI_TYPENAME | SHGFI_ICON;
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            Default::default(),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    assert_ne!(ok, 0, "Shell 没有解析出文件信息");

    let type_name = String::from_utf16_lossy(
        &info.szTypeName[..info
            .szTypeName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(info.szTypeName.len())],
    );
    assert!(
        type_name.starts_with("RarkZip"),
        "扩展名没有解析到 RarkZip 的 ProgID，类型名 = {type_name:?}"
    );
    assert!(!info.hIcon.is_invalid(), "Shell 没有给出文件图标");
    unsafe {
        let _ = DestroyIcon(HICON(info.hIcon.0));
    }

    unregister_association(ShellScope::CurrentUser, extension).expect("清理文件关联");
}
