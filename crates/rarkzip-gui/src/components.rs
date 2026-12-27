use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Colorize as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::Palette;

pub use gpui_kit::assets::IconName;

/// 所有按钮、下拉框与输入框共用的控件高度。
///
/// 32px 是 Windows 11 / WinUI 的控件高度：输入框与标准按钮同高，窗口控件更紧凑。
/// 原来是 36px，偏松。
pub const CONTROL_HEIGHT: f32 = 32.0;
/// 工具栏图标按钮的点击区域。
pub const ICON_BUTTON_SIZE: f32 = 32.0;
/// 工具栏图标按钮的高度。
pub const ICON_BUTTON_HEIGHT: f32 = 32.0;
/// 窗口控制按钮（最小化/最大化/关闭）的边长。
///
/// 固定 32 的正方形，**不跟随标题栏高度**：48 高的标题栏里塞 48 的按钮会让
/// 三枚按钮连成一条通栏色带，和旁边的裸图标撞在一起。对齐 dmrs 的取值。
pub const WIN_CONTROL_SIZE: f32 = 32.0;
/// 窗口控制按钮之间的间距。圆角 8 挨着放会连成一排胶囊，留 2 才看得出是三枚。
pub const WIN_CONTROL_GAP: f32 = 2.0;
/// 工具栏图标的图形尺寸。
///
/// 固定 16px：32 的按钮里放 16 的图标，四周各留 8，视觉重量才和文字行相当。
pub const TOOLBAR_ICON_SIZE: f32 = 16.0;
/// 标题栏高度。与 `theme::TITLEBAR_HEIGHT` 同一数值，供布局侧引用。
pub const TITLEBAR_HEIGHT: f32 = crate::theme::TITLEBAR_HEIGHT;
/// 列头高度。
pub const HEADER_HEIGHT: f32 = 30.0;
/// 列表行高度（标准密度）。
pub const ROW_HEIGHT: f32 = 32.0;

/// 所有单行输入框共用的外框与聚焦高亮。
///
/// 输入框平时是 `line_strong` 的 1px 圆角边框；聚焦时边框保持不动，
/// 只在底边内侧画一条 2px 的强调色直条（两端留出圆角半径，不跟着圆角上弯）。
/// 内部 `Input` 关闭自带的胶囊外框和 3px 光晕，由这里统一负责底色、描边与裁剪。
///
/// 聚焦状态取自输入框自己的 focus handle；各页面需要订阅
/// [`observe_input_focus`]，在 Focus/Blur 时通知视图重绘。
pub fn input_box(
    palette: &Palette,
    state: &Entity<InputState>,
    window: &Window,
    cx: &App,
    input: Input,
) -> Div {
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    let input_bg = if palette.dark {
        palette.line_strong.mix_oklab(transparent_black(), 0.3)
    } else {
        palette.bg
    };
    let line = palette.line_strong;
    let accent = palette.accent;
    let radius = px(crate::theme::RADIUS_MD);
    // 底边用 1px 内阴影模拟，圆角处顺着外框收弧。
    let bottom_rule = BoxShadow::new(px(0.0), px(-1.0), line)
        .inset()
        .blur_radius(px(0.0));
    div()
        .relative()
        .w_full()
        .h(px(CONTROL_HEIGHT))
        .rounded(radius)
        .bg(input_bg)
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(line)
        .shadow(vec![bottom_rule])
        .overflow_hidden()
        // 聚焦下划线是独立的直条，左右各缩进一个圆角半径，两端保持平直。
        .child(
            div()
                .absolute()
                .left(radius)
                .right(radius)
                .bottom(px(0.0))
                .h(px(2.0))
                .when(focused, move |this| this.bg(accent)),
        )
        // Input 自带的上下 8px padding 在 32px 外框里会把行盒挤得偏下；
        // 改为零上边距 + 2px 下边距，让行盒在 31px 内容区里垂直居中，
        // 并按中文字体的行盒中心再上提约 1px（`pb(2px)`）。
        //
        // 注意不能写 `input.h_full()`：`Input` 自己有同名的固有方法，只对
        // 多行模式生效，单行下会被悄悄忽略，高度仍由 rem 驱动的 `input_h`
        // 决定（主窗口 rem=字号13px 时只有 26px，文字就偏上 3px）。用
        // `size_full()` 走 `Styled` 把外框真正撑满 32px，不再受 rem 影响。
        .child(
            input
                .appearance(false)
                .focus_bordered(false)
                .size_full()
                .pt(px(0.0))
                .pb(px(2.0)),
        )
}

/// 输入框获得/失去焦点时通知所属视图重绘，让 [`input_box`] 切换底部下划线。
pub fn observe_input_focus<V: 'static>(cx: &mut Context<V>, state: &Entity<InputState>) {
    cx.subscribe(state, |_: &mut V, _, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Focus | InputEvent::Blur) {
            cx.notify();
        }
    })
    .detach();
}

/// Run a native file dialog away from the GPUI main thread.
///
/// GPUI holds a mutable `App` borrow while dispatching input. A blocking
/// `rfd::FileDialog` starts a nested Win32 message loop on that thread, which
/// can re-enter GPUI and panic with `RefCell already borrowed`. Keeping the
/// dialog on a dedicated thread avoids that re-entrancy; the modal dialog stays
/// responsive while the UI thread waits for the picked path.
pub fn file_dialog<T, F>(dialog: F) -> T
where
    T: Send + Default + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

        let previous = unsafe { GetForegroundWindow() };
        let result = spawn_dialog(None, dialog);
        if !previous.is_invalid() {
            let _ = unsafe { SetForegroundWindow(previous) };
        }
        result
    }
    #[cfg(not(target_os = "windows"))]
    {
        dialog()
    }
}

/// 与 [`file_dialog`] 相同，并在对话框关闭后重新激活 `window`。
/// 独立功能窗口（新建压缩包/文件哈希/密码恢复）必须使用这个版本，否则
/// 对话框关闭后 Windows 会把焦点交还给主窗口。
///
/// 注意：不能在对话框线程把 `window` 设为 owner。GPUI 主线程在等待对话框
/// 结果时是阻塞的，owner 线程无响应会让文件对话框无法显示/卡死。
pub fn file_dialog_in<T, F>(window: &Window, dialog: F) -> T
where
    T: Send + Default + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;

        let hwnd = window_hwnd(window).map(|hwnd| hwnd as isize);
        // 对话框期间禁用同进程的其他顶层窗口（主要是主窗口），这样对话框
        // 关闭后 Windows 不会先激活主窗口再让我们抢回，避免可见的焦点闪动。
        let disabled = hwnd.map(disable_other_windows).unwrap_or_default();
        // 对话框线程在 Show 返回后立刻激活功能窗口。
        let result = spawn_dialog(hwnd, dialog);
        window.activate_window();
        if !disabled.is_empty() {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(200));
                for hwnd in disabled {
                    let _ = unsafe {
                        EnableWindow(
                            windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void),
                            true,
                        )
                    };
                }
            });
        }
        result
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        dialog()
    }
}

#[cfg(target_os = "windows")]
fn window_hwnd(window: &Window) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::RawWindowHandle;

    match raw_window_handle::HasWindowHandle::window_handle(window)
        .ok()?
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

/// 禁用同进程的其他可见顶层窗口（保留功能窗口自身），返回被禁用的句柄。
/// 调用发生在 GPUI 线程阻塞前，同线程 `EnableWindow` 不会死锁。
#[cfg(target_os = "windows")]
fn disable_other_windows(feature: isize) -> Vec<isize> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetTopWindow, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_HWNDNEXT,
    };

    let mut disabled = Vec::new();
    let pid = std::process::id();
    let mut hwnd = unsafe { GetTopWindow(None) }.unwrap_or_default();
    while !hwnd.is_invalid() {
        let mut window_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
        if window_pid == pid
            && hwnd.0 as isize != feature
            && unsafe { IsWindowVisible(hwnd).as_bool() }
            && unsafe { IsWindowEnabled(hwnd).as_bool() }
        {
            let _ = unsafe { EnableWindow(hwnd, false) };
            disabled.push(hwnd.0 as isize);
        }
        hwnd = unsafe { GetWindow(hwnd, GW_HWNDNEXT) }.unwrap_or_default();
    }
    disabled
}

#[cfg(target_os = "windows")]
fn spawn_dialog<T, F>(activate_after: Option<isize>, dialog: F) -> T
where
    T: Send + Default + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("rarkzip-file-dialog".to_string())
        .spawn(move || {
            let result = dialog();
            if let Some(hwnd) = activate_after {
                use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
                let _ = unsafe {
                    SetForegroundWindow(windows::Win32::Foundation::HWND(
                        hwnd as *mut std::ffi::c_void,
                    ))
                };
            }
            let _ = sender.send(result);
        });
    receiver.recv().unwrap_or_default()
}

pub fn progress_bar(percent: f32, palette: &Palette, color: Hsla) -> impl IntoElement {
    let width = percent.clamp(0.0, 100.0);
    div()
        .h(px(4.0))
        .w_full()
        .rounded(px(99.0))
        .bg(palette.panel)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(width / 100.0))
                .rounded(px(99.0))
                .bg(color),
        )
}

pub fn empty_panel(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .text_size(crate::theme::font_px(12.5))
        .text_color(palette.sub)
        .child(text.into())
}

pub fn chip(text: impl Into<SharedString>, palette: &Palette) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(palette.line)
        .text_size(crate::theme::font_px(12.5))
        .text_color(palette.sub)
        .child(text.into())
}

pub fn icon(icon: IconName, color: Hsla, size: f32) -> Icon {
    Icon::new(icon).text_color(color).size(px(size))
}
