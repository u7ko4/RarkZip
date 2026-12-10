//! Windows 11 的 Mica 窗口底材。
//!
//! 底材由 `gpui-pre` 的 `WindowBackgroundAppearance::MicaBackdrop` 申请（它会把交换链挂到
//! DWM 上，客户区的半透明像素直接透到材质上）。这里补的是 GPUI 不管的两件事，外加一个
//! 「到底开没开成」的判据：
//!
//! - `DWMWA_SYSTEMBACKDROP_TYPE = 38`，值 2 = Mica（主窗口底材）、4 = Mica Alt。
//!   这是 Win11 22H2 起给 WinUI 3 用的正式接口，比旧的 `SetWindowCompositionAttribute`
//!   干净——不会自己再画一层模糊。返回值同时用来判定：Win10 上返回 `E_INVALIDARG`，
//!   此时窗口退回不透明底色，界面照样能用，只是不透壁纸。
//! - `DWMWA_WINDOW_CORNER_PREFERENCE = 33` 交给 DWM 切圆角：自己 clip 会把系统投影
//!   一起切掉，窗口边上会留黑边。
//! - `DWMWA_USE_IMMERSIVE_DARK_MODE = 20` 跟着主题走。不切这个，深色界面会压在
//!   浅色 Mica 上，材质和内容对不上。
//!
//! 注意：Mica 只在 Win11 22000+ 且系统「透明效果」开启时真正可见。浅色模式下 Mica
//! 本身就是接近 `#F3F3F3` 的极淡材质，看起来很像纯色——这是系统行为，不是没生效。

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::HWND;

/// 上一次写进 DWM 的深浅，避免每帧重复调用。
static LAST_DARK: AtomicBool = AtomicBool::new(false);

/// 窗口创建后调一次：切圆角、同步深浅、开 Mica。返回 Mica 是否真的开成。
///
/// `alt` 为真时申请 Mica Alt（`DWMSBT_TABBEDWINDOW`，值 4）：着色更重，
/// 适合标题栏带命令区的长驻主窗口；工具窗口保持普通 Mica。
#[cfg(windows)]
pub fn setup(hwnd: isize, dark: bool, alt: bool) -> bool {
    if hwnd == 0 {
        return false;
    }
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };
    let hwnd_raw = hwnd;
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);

    unsafe {
        // 圆角失败也无所谓（Win10 上窗口本来就是直角），不参与成败判定。
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const core::ffi::c_void,
            4,
        );
        sync_dark(hwnd_raw, dark);
        // 2 = DWMSBT_MAINWINDOW（Mica），4 = DWMSBT_TABBEDWINDOW（Mica Alt）。
        let backdrop: u32 = if alt { 4 } else { 2 };
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const core::ffi::c_void,
            4,
        );
        hr.is_ok()
    }
}

#[cfg(not(windows))]
pub fn setup(_hwnd: isize, _dark: bool, _alt: bool) -> bool {
    false
}

/// 主题切换时跟着改 DWM 的深浅，否则深色界面会压在浅色 Mica 上。
#[cfg(windows)]
pub fn sync_dark(hwnd: isize, dark: bool) {
    if hwnd == 0 {
        return;
    }
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let value: i32 = i32::from(dark);
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &value as *const _ as *const core::ffi::c_void,
            4,
        );
    }
    LAST_DARK.store(dark, Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn sync_dark(_hwnd: isize, _dark: bool) {}

/// `sync_dark` 的去重版：只有深浅真的变了才调 DWM。主题切换时调用。
pub fn sync_dark_if_changed(hwnd: isize, dark: bool) {
    if LAST_DARK.load(Ordering::Relaxed) != dark {
        sync_dark(hwnd, dark);
    }
}

/// 从窗口取出 HWND 的数值形式。
///
/// `Window` 自己有个同名方法返回 `AnyWindowHandle`，这里显式用 trait 的限定调用避开它。
#[cfg(windows)]
pub fn hwnd_of(window: &gpui_kit::Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => win32.hwnd.get() as isize,
        _ => 0,
    }
}
