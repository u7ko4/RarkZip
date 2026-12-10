//! 界面重设计（Vol.1 / Vol.2）共用的视觉组件。
//!
//! 设计稿使用浅色卡片、12px 圆角、靛蓝强调色与 30px 页面留白。
//! 这里的辅助函数只负责外观与交互语义，业务状态仍由 `MainView` 持有。

use gpui_kit::component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::{icon, IconName, CONTROL_HEIGHT};
use crate::theme::{Palette, RADIUS_LG, RADIUS_MD, RADIUS_SM};

/// 功能页内容区的最大宽度，与设计稿窗口一致。
pub const PAGE_MAX_WIDTH: f32 = 1100.0;
/// 功能页左右留白。
pub const PAGE_PAD_X: f32 = 30.0;

type ClickCallback = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

fn handler(
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    on_click
}

/// 面板内的竖直滚动条：贴右边缘、轨道透明、滚动时出现、空闲自动淡出。
///
/// 放在一个绝对定位的窄条里，不占用内容宽度；只有滑块可见，
/// 浅色下是中性灰、暗色下是浅灰，与窗口的底色分层保持一致。
pub fn v_scrollbar<H: ScrollbarHandle + Clone>(
    id: &'static str,
    handle: &H,
    palette: &Palette,
) -> AnyElement {
    v_scrollbar_sized(id, handle, palette, None)
}

/// 同上，但显式指定内容高度。
///
/// 虚拟列表（`v_virtual_list`）自己管滚动，不会回写句柄的 max_offset，
/// 滚动条据此算不出内容尺寸；这时需要外部把总高度告诉它。
pub fn v_scrollbar_sized<H: ScrollbarHandle + Clone>(
    id: &'static str,
    handle: &H,
    palette: &Palette,
    content_height: Option<f32>,
) -> AnyElement {
    // line_strong 在暗色主题下几乎和底色同值，改用 muted 加透明度，
    // 浅色/暗色都能读出来，又不抢内容。
    let thumb = palette.muted.opacity(0.5);
    let mut bar = Scrollbar::vertical(handle)
        .id(id)
        .mode(ScrollbarMode::Scrolling)
        // 以覆盖层自身的布局盒作为视口：否则滑块会画在句柄记录的视口
        // 右边缘（例如表格宽于窗口时会被推到屏幕外）。
        .viewport_from_layout();
    if let Some(height) = content_height {
        bar = bar.scroll_size(size(px(0.0), px(height)));
    }
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(px(10.0))
        .child(bar.styles(|styles| {
            styles
                .track(|style| style.bg(transparent_black()).width(px(10.0)))
                .thumb(|style| {
                    style
                        .width(px(6.0))
                        .inset(px(2.0))
                        .radius(px(3.0))
                        .min_length(px(28.0))
                        .bg(thumb)
                })
                .thumb_hover(|style| style.width(px(6.0)).bg(palette.muted.opacity(0.85)))
                .thumb_active(|style| style.width(px(6.0)).bg(palette.sub.opacity(0.9)))
        }))
        .into_any_element()
}

/// 对话框/大浮层的投影，参数对齐 dmrs 的 `elev_dialog`：
/// 浅色两层接触影，深色两层外影 + 内侧发丝线。面积大的面板需要比
/// 菜单重一档，但不再用旧版那种发黑的重阴影。
pub fn elev_dialog(palette: &Palette) -> Vec<BoxShadow> {
    let shadow = |hex: u32, alpha: f32, y: f32, blur: f32| {
        BoxShadow::new(px(0.0), px(y), crate::theme::color(hex).opacity(alpha))
            .blur_radius(px(blur))
    };
    if palette.dark {
        vec![
            shadow(0x000000, 0.35, 1.0, 3.0),
            shadow(0x000000, 0.40, 6.0, 12.0),
            BoxShadow::new(
                px(0.0),
                px(0.0),
                crate::theme::color(0xCDD0D5).opacity(0.14),
            )
            .inset(),
        ]
    } else {
        vec![
            shadow(0x141414, 0.16, 0.0, 2.0),
            shadow(0x141414, 0.16, 3.0, 8.0),
        ]
    }
}

/// 纸面卡片：1px 发丝线 + 8px 圆角，不使用投影。
///
/// 卡片底色现在接近实白，边界交给 10% 的 `line` 就够；早期卡底只有 66% 白，
/// 与纸面几乎同色，只能用 22% 的强描边分区，满屏都是一圈深灰线。
pub fn card(palette: &Palette) -> Div {
    div()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(palette.line)
        .bg(palette.card)
}

/// 浮动内容卡：Mica 下是"纸面 + 边距"的一张纸。
///
/// 这是整套改造的核心容器——内容不再铺满窗口，而是浮在材质上的一张纸。
/// 分层只靠 1px 发丝线和近白纸面，不加投影：Mica 本身带光照方向，
/// 再叠一层阴影会把内容读成弹层。
///
/// 上边**不留缝**：纸直接贴住 48px 标题栏，页签/按钮在栏里居中后自然
/// 上下各 8；再加 `mt` 会把标题栏和内容拆成两条互不相干的横带。
pub fn floating_card(palette: &Palette) -> Div {
    div()
        .rounded(px(RADIUS_MD))
        .bg(palette.paper)
        .border_1()
        .border_color(palette.line)
        .mx(px(palette.paper_gap))
        .mb(px(palette.paper_gap))
        .overflow_hidden()
}

/// 分组标题行：标题在卡外，右侧可以挂一个动作按钮。
///
/// dmrs 的做法是「标题回答这一块讲什么，卡片只装行」。把标题塞进卡内，
/// 每张卡就变成一个小页面，页面里再出现第二个标题时层级立刻乱掉。
pub fn section_head(
    palette: &Palette,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
) -> AnyElement {
    let description = description.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(crate::theme::font_px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.sub)
                        .child(title.into()),
                )
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(crate::theme::font_px(11.5))
                            .text_color(palette.muted)
                            .child(description),
                    )
                }),
        )
        .when_some(trailing, |this, trailing| {
            this.child(div().flex_none().child(trailing))
        })
        .into_any_element()
}

/// 完整分组：卡外标题 + 卡片本体。
pub fn section(
    palette: &Palette,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    card: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .child(section_head(palette, title, description, trailing))
        .child(card)
        .into_any_element()
}

/// 卡内行之间的发丝线：内缩 20，和行文字左边缘对齐。
pub fn row_separator(palette: &Palette) -> AnyElement {
    div()
        .h(px(1.0))
        .mx(px(20.0))
        .bg(palette.line)
        .into_any_element()
}

/// 页脚内容：左侧状态/说明，右侧紧凑动作组。
///
/// 页脚的外框（贴底、上边线、内距）由 `page_shell_inner` 负责，
/// 这里只解决对齐：状态不能被按钮挤成两行，动作永远贴右。
pub fn footer_row(leading: AnyElement, actions: Vec<AnyElement>) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(12.0))
        .child(div().flex_1().min_w_0().child(leading))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .children(actions),
        )
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTone {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

/// 统一动作按钮：32px 高 / 12.5px 字 / 8px 圆角。
///
/// - Primary：强调色实底；
/// - Secondary：**透明底 + 1px line_strong 轮廓**。纸面上再铺一层按钮底色
///   会读成第二张卡片，轮廓已经足够让它立住；
/// - Quiet：无底无框，悬停才出墨洗；
/// - Danger：红字 + 淡红悬停。
///
/// 禁用态用中性灰（`line`），不是把强调色整体调透明：Mica 下纸面半透，
/// 淡化的强调色会变成一块脏色，而中性灰读起来就是"不能点"。
pub fn action_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
    tone: ActionTone,
    disabled: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    let id = id.into();
    // 按钮的 id 同时作为测试/调试选择器：页面里的动作按钮不再另包一层，
    // 自动化仍能按原来的名字点到它。
    let debug_id = id.to_string();
    let mut button = div()
        .id(id)
        .debug_selector(move || debug_id.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(CONTROL_HEIGHT))
        .px(px(if tone == ActionTone::Quiet {
            10.0
        } else {
            14.0
        }))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .rounded(px(RADIUS_MD))
        .text_size(crate::theme::font_px(12.5));

    match tone {
        ActionTone::Primary if !disabled => {
            button = button.bg(palette.accent).text_color(palette.accent_text);
        }
        ActionTone::Primary => {
            button = button.bg(palette.line).text_color(palette.muted);
        }
        ActionTone::Secondary if !disabled => {
            button = button
                .border_1()
                .border_color(palette.line_strong)
                .text_color(palette.text);
        }
        ActionTone::Secondary => {
            button = button
                .border_1()
                .border_color(palette.line)
                .text_color(palette.muted);
        }
        ActionTone::Quiet if !disabled => {
            button = button.text_color(palette.sub);
        }
        ActionTone::Quiet => {
            button = button.text_color(palette.muted);
        }
        ActionTone::Danger if !disabled => {
            button = button
                .border_1()
                .border_color(palette.bad.opacity(0.45))
                .text_color(palette.bad);
        }
        ActionTone::Danger => {
            button = button
                .border_1()
                .border_color(palette.line)
                .text_color(palette.muted);
        }
    }

    if let Some(icon_name) = icon_name {
        let icon_color = if disabled {
            palette.muted
        } else {
            match tone {
                ActionTone::Primary => palette.accent_text,
                ActionTone::Secondary => palette.sub,
                ActionTone::Quiet => palette.muted,
                ActionTone::Danger => palette.bad,
            }
        };
        button = button.child(icon(icon_name, icon_color, 15.0));
    }
    button = button.child(label);

    if disabled {
        button = button.cursor_default();
    } else {
        button = match tone {
            ActionTone::Primary => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.accent_hover))
                .active(|style| style.bg(palette.accent_active))
                .on_click(handler(onclick)),
            ActionTone::Secondary => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.hover))
                .active(|style| style.bg(palette.hover_strong))
                .on_click(handler(onclick)),
            ActionTone::Quiet => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.hover).text_color(palette.text))
                .active(|style| style.bg(palette.hover_strong).text_color(palette.text))
                .on_click(handler(onclick)),
            ActionTone::Danger => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.bad_soft))
                .active(|style| style.bg(palette.bad_soft))
                .on_click(handler(onclick)),
        };
    }
    button.into_any_element()
}

/// 对话框底部按钮的色调。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogTone {
    Primary,
    Secondary,
    Danger,
}

/// 对话框主按钮：对齐 dmrs 的 `dlg_btn`。
/// 32 高 / 左右 14 / 圆角 8 / 12.5 字，实心强调色，不带图标。
pub fn dialog_primary_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    disabled: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    dialog_button(palette, id, label, DialogTone::Primary, disabled, onclick)
}

/// 对话框次按钮：透明底 + `line_strong` 描边，悬停加 wash。
pub fn dialog_secondary_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    dialog_button(palette, id, label, DialogTone::Secondary, false, onclick)
}

/// 对话框危险按钮：实心 `bad`，用于不可撤销的删除/退出。
pub fn dialog_danger_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    dialog_button(palette, id, label, DialogTone::Danger, false, onclick)
}

fn dialog_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: DialogTone,
    disabled: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    let id = id.into();
    let debug_id = id.to_string();
    let mut button = div()
        .id(id)
        .debug_selector(move || debug_id.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(CONTROL_HEIGHT))
        .px(px(14.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD))
        .text_size(crate::theme::font_px(12.5));

    match (tone, disabled) {
        (DialogTone::Primary, false) => {
            button = button
                .bg(palette.accent)
                .text_color(palette.accent_text)
                .font_weight(FontWeight::MEDIUM);
        }
        (DialogTone::Primary, true) => {
            button = button.bg(palette.line).text_color(palette.muted);
        }
        (DialogTone::Secondary, false) => {
            button = button
                .border_1()
                .border_color(palette.line_strong)
                .text_color(palette.text);
        }
        (DialogTone::Secondary, true) => {
            button = button
                .border_1()
                .border_color(palette.line)
                .text_color(palette.muted);
        }
        (DialogTone::Danger, false) => {
            button = button
                .bg(palette.bad)
                .text_color(palette.accent_text)
                .font_weight(FontWeight::MEDIUM);
        }
        (DialogTone::Danger, true) => {
            button = button.bg(palette.line).text_color(palette.muted);
        }
    }

    if disabled {
        button = button.cursor_default();
    } else {
        button = match tone {
            DialogTone::Primary => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.accent_hover))
                .active(|style| style.bg(palette.accent_active)),
            DialogTone::Secondary => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.hover).border_color(palette.line))
                .active(|style| style.bg(palette.hover_strong)),
            DialogTone::Danger => button
                .cursor_pointer()
                .hover(|style| style.bg(palette.bad_hover))
                .active(|style| style.bg(palette.bad)),
        }
        .on_click(handler(onclick));
    }
    button.child(label).into_any_element()
}

/// 分段控件的容器（34px 高，3px 内距）。
pub fn segmented_bar(palette: &Palette, children: Vec<AnyElement>) -> AnyElement {
    div()
        .h(px(34.0))
        .p(px(3.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(palette.line)
        .bg(palette.panel)
        .children(children)
        .into_any_element()
}

/// 分段控件里的一项。选中块在亮色下是白卡，暗色下是中性提亮。
pub fn segment_item(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
    selected: bool,
) -> Stateful<Div> {
    let label = label.into();
    let selected_bg = if palette.dark {
        palette.selection
    } else {
        palette.card
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(28.0))
        .px(px(12.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .rounded(px(8.0))
        .text_size(crate::theme::font_px(12.5))
        .when(selected, |this| {
            this.bg(selected_bg)
                .text_color(palette.text)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!selected, |this| {
            this.text_color(palette.sub)
                .hover(|style| style.bg(palette.hover).text_color(palette.text))
        })
        .when_some(icon_name, |this, icon_name| {
            this.child(icon(
                icon_name,
                if selected {
                    palette.text
                } else {
                    palette.muted
                },
                14.0,
            ))
        })
        .child(label)
}

/// 多选过滤芯片（哈希算法列这类"可以同时开几个"的开关）。
pub fn filter_chip(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(28.0))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .border_1()
        .border_color(if selected {
            palette.accent.opacity(0.45)
        } else {
            palette.line
        })
        .bg(if selected {
            palette.accent_soft
        } else {
            transparent_black()
        })
        .text_size(crate::theme::font_px(12.0))
        .text_color(if selected {
            palette.accent
        } else {
            palette.sub
        })
        .cursor_pointer()
        .hover(|style| {
            if selected {
                style
            } else {
                style
                    .border_color(palette.line_strong)
                    .text_color(palette.text)
            }
        })
        .child(label)
}

/// 空状态：图标 + 一句主文案 + 一句说明，纵向居中。
pub fn empty_state(
    palette: &Palette,
    icon_name: IconName,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    min_height: f32,
) -> AnyElement {
    let description = description.into();
    div()
        .w_full()
        .min_h(px(min_height))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .py(px(18.0))
        .child(
            div()
                .w(px(42.0))
                .h(px(42.0))
                .mb(px(2.0))
                .rounded(px(10.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(palette.panel)
                .child(icon(icon_name, palette.muted, 20.0)),
        )
        .child(
            div()
                .text_size(crate::theme::font_px(13.0))
                .text_color(palette.sub)
                .child(title.into()),
        )
        .when(!description.is_empty(), |this| {
            this.child(
                div()
                    .text_size(crate::theme::font_px(12.0))
                    .text_color(palette.muted)
                    .child(description),
            )
        })
        .into_any_element()
}

pub fn field_label(palette: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .mb(px(7.0))
        .text_size(crate::theme::font_px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.sub)
        .child(text.into())
}

pub fn secondary_action(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    action_button(
        palette,
        id,
        label,
        None,
        ActionTone::Secondary,
        false,
        onclick,
    )
}

pub fn primary_icon_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    name: IconName,
    palette: &Palette,
    disabled: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    action_button(
        palette,
        id,
        label,
        Some(name),
        ActionTone::Primary,
        disabled,
        onclick,
    )
}

pub fn secondary_icon_action(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    name: IconName,
    _tint: Hsla,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    action_button(
        palette,
        id,
        label,
        Some(name),
        ActionTone::Secondary,
        false,
        onclick,
    )
}

pub fn link_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: &Palette,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(26.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(crate::theme::font_px(12.0))
        .text_color(palette.accent)
        .hover(|style| style.bg(palette.accent_soft))
        .on_click(onclick)
        .child(label)
        .into_any_element()
}

/// 28px 无边框图标按钮（表格操作列、任务卡片操作）。
pub fn icon_action(
    palette: &Palette,
    id: impl Into<ElementId>,
    name: IconName,
    tint: Hsla,
    disabled: bool,
    tip: &'static str,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut element = div()
        .id(id)
        .role(Role::Button)
        .aria_label(tip)
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD))
        .when(disabled, |this| this.opacity(0.3))
        .when(!disabled, |this| {
            this.cursor_pointer()
                // 图标按钮的悬停是**中性墨洗**，不是浅强调色：
                // dmrs 里这一类按钮一律用 wash_strong，强调色只留给主按钮和选中态。
                // 用 accent_soft 会让一排小图标在悬停时整片泛蓝，抢走视线。
                .hover(|style| style.bg(palette.hover_strong))
                .on_click(handler(onclick))
        });
    element = element.child(icon(name, tint, 15.0));
    element.into_any_element()
}

/// 危险操作图标按钮：悬停时使用浅红底。
pub fn danger_icon_action(
    palette: &Palette,
    id: impl Into<ElementId>,
    name: IconName,
    disabled: bool,
    tip: &'static str,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut element = div()
        .id(id)
        .role(Role::Button)
        .aria_label(tip)
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD))
        .when(disabled, |this| this.opacity(0.3))
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(palette.bad_soft))
                .on_click(handler(onclick))
        });
    element = element.child(icon(name, palette.sub, 15.0));
    element.into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagTone {
    Neutral,
    Accent,
    Manual,
    Ok,
    Danger,
}

pub fn tag(palette: &Palette, text: impl Into<SharedString>, tone: TagTone) -> AnyElement {
    let (fg, bg) = match tone {
        TagTone::Neutral => (palette.sub, palette.panel),
        TagTone::Accent => (palette.accent, palette.accent_soft),
        TagTone::Manual => (palette.warn, palette.warn_soft),
        TagTone::Ok => (palette.ok, palette.ok_soft),
        TagTone::Danger => (palette.bad, palette.bad_soft),
    };
    div()
        .h(px(20.0))
        .px(px(8.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .border_1()
        .border_color(bg)
        .bg(bg)
        .text_size(crate::theme::font_px(11.0))
        .text_color(fg)
        .child(text.into())
        .into_any_element()
}

/// 计数徽标（标题旁的计数、状态计数）。
pub fn pill(palette: &Palette, text: impl Into<SharedString>, tone: TagTone) -> AnyElement {
    let (fg, bg) = match tone {
        TagTone::Neutral => (palette.sub, palette.panel),
        TagTone::Accent => (palette.accent, palette.accent_soft),
        TagTone::Manual => (palette.warn, palette.warn_soft),
        TagTone::Ok => (palette.ok, palette.ok_soft),
        TagTone::Danger => (palette.bad, palette.bad_soft),
    };
    div()
        .h(px(22.0))
        .px(px(9.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .gap(px(6.0))
        .bg(bg)
        .text_size(crate::theme::font_px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(text.into())
        .into_any_element()
}

pub fn page_head(
    palette: &Palette,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    trailing: AnyElement,
) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(crate::theme::font_px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(crate::theme::font_px(13.0))
                        .text_color(palette.sub)
                        .child(subtitle.into()),
                ),
        )
        .child(div().flex_none().child(trailing))
}

/// 无页头版本：主窗口内的二级页（任务中心）用，
/// 内容仍装在一张浮起的纸里，和设置页保持同一种页面形态。
pub fn page_shell_bare(
    palette: &Palette,
    body: Vec<AnyElement>,
    footer: Option<AnyElement>,
) -> AnyElement {
    page_shell_inner(palette, None, body, footer)
}

/// 独立工具窗口的页面骨架：内容直接落在 Mica 上，不再先铺一层整页卡。
///
/// 整页卡会让窗口变成「窗口 → 大卡 → 小卡」三层，材质被盖掉，分组卡也失去
/// 边界感；工具窗口本身没有主窗口那套壳层，不需要再靠一张纸来承载内容。
/// 只有真正需要分组/交互的区域（表单组、拖放区、结果）才用 `card()`。
pub fn tool_shell(
    palette: &Palette,
    body: Vec<AnyElement>,
    footer: Option<AnyElement>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .child(
            div()
                .id("tool-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .overflow_y_scroll()
                .child(
                    div().w_full().flex().justify_center().child(
                        div()
                            .w_full()
                            .max_w(px(PAGE_MAX_WIDTH))
                            .px(px(24.0))
                            // 顶距收小：工具窗口没有整页纸，内容直接贴着标题栏，
                            // 18px 会在标题和第一组内容之间留出一条空带。
                            .pt(px(8.0))
                            .pb(px(20.0))
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .children(body),
                    ),
                ),
        )
        .when_some(footer, |this, footer| {
            this.child(
                div()
                    .flex_none()
                    .w_full()
                    .flex()
                    .justify_center()
                    .border_t_1()
                    .border_color(palette.line)
                    .child(
                        div()
                            .w_full()
                            .max_w(px(PAGE_MAX_WIDTH))
                            .px(px(24.0))
                            .pt(px(10.0))
                            .pb(px(10.0))
                            .child(footer),
                    ),
            )
        })
        .into_any_element()
}

fn page_shell_inner(
    palette: &Palette,
    head: Option<Div>,
    body: Vec<AnyElement>,
    footer: Option<AnyElement>,
) -> AnyElement {
    // 整页不再铺底色：材质从窗口壳透出来，内容装在一张浮起的纸里。
    //
    // 必须是**纵向** flex：这张纸里装的是「可滚动的正文 + 贴底的页脚」两段。
    // 早先写成 `.flex()`（横向），页脚会和正文并排放到右侧，同时把正文的
    // 宽度压成内容宽——整页看着就是"操作栏飞到了右上角、表单只占半屏"。
    let card = floating_card(palette)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        // 不能再加 w_full：宽 100% 之外还有左右 paper_gap，会从右边溢出被裁掉。
        // 外层是纵向 flex，交叉轴默认 stretch，已经会填满可用宽度。
        .child(
            div()
                .id("page-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div().w_full().flex().justify_center().child(
                        div()
                            .w_full()
                            .max_w(px(PAGE_MAX_WIDTH))
                            .px(px(PAGE_PAD_X))
                            .pt(px(18.0))
                            .pb(px(18.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .children(head)
                            .children(body),
                    ),
                ),
        )
        .when_some(footer, |this, footer| {
            // 页脚留在纸内：它属于这张卡，不是窗口的一条横带。
            this.child(
                div()
                    .flex_none()
                    .w_full()
                    .flex()
                    .justify_center()
                    .border_t_1()
                    .border_color(palette.line)
                    .child(
                        div()
                            .w_full()
                            .max_w(px(PAGE_MAX_WIDTH))
                            .px(px(PAGE_PAD_X))
                            .pt(px(10.0))
                            .pb(px(12.0))
                            .child(footer),
                    ),
            )
        });
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(card)
        .into_any_element()
}

pub fn info_note(palette: &Palette, text: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(crate::theme::font_px(12.0))
        .text_color(palette.muted)
        .child(icon(IconName::Info, palette.muted, 14.0))
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// 卡片下方的脚注：与卡片固定留出 10px，避免“零间距 + 行高”造成的
/// 忽紧忽松；图标与卡片内容列对齐，读作上面卡片的说明而不是独立段落。
pub fn card_note(palette: &Palette, text: impl Into<SharedString>) -> AnyElement {
    div()
        .mt(px(10.0))
        .child(info_note(palette, text))
        .into_any_element()
}

/// 低强调文字按钮（分组级的“全选 / 清空”）：平时走中性色，
/// 悬停才出底色与强调色，避免一页里出现一排强调色链接。
pub fn quiet_link_action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    palette: &Palette,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(24.0))
        .px(px(7.0))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(crate::theme::font_px(12.0))
        .text_color(palette.sub)
        .hover(|style| style.bg(palette.hover).text_color(palette.accent))
        .on_click(onclick)
        .child(label)
        .into_any_element()
}

/// 26px 圆形步骤点 + 标签。
pub fn step_dot(
    palette: &Palette,
    index: usize,
    label: &'static str,
    state: StepState,
) -> AnyElement {
    let (dot_fg, dot_bg, dot_border, label_color) = match state {
        StepState::Active => (
            palette.accent_text,
            palette.accent,
            palette.accent_soft,
            palette.text,
        ),
        StepState::Done => (
            palette.accent,
            palette.accent_soft,
            palette.accent_soft,
            palette.sub,
        ),
        StepState::Pending => (palette.muted, palette.panel, palette.line, palette.muted),
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(99.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(dot_bg)
                .border(px(1.0))
                .border_color(dot_border)
                .text_size(crate::theme::font_px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(dot_fg)
                .child(index.to_string()),
        )
        .child(
            div()
                .text_size(crate::theme::font_px(13.0))
                .when(state == StepState::Active, |this| {
                    this.font_weight(FontWeight::SEMIBOLD)
                })
                .text_color(label_color)
                .child(label),
        )
        .into_any_element()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Active,
    Done,
    Pending,
}

pub fn step_line(palette: &Palette) -> Div {
    div()
        .w(px(44.0))
        .h(px(1.5))
        .flex_none()
        .mx(px(12.0))
        .bg(palette.line_strong)
}

/// 自定义开关；整块可点击，带无障碍 Switch 语义。
pub fn switch(
    palette: &Palette,
    id: impl Into<ElementId>,
    checked: bool,
    label: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .id(id)
                .role(Role::Switch)
                .aria_label(label.clone())
                .aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .w(px(36.0))
                .h(px(20.0))
                .rounded(px(99.0))
                .relative()
                .cursor_pointer()
                .bg(if checked {
                    palette.accent
                } else {
                    palette.line_strong
                })
                .on_click(handler(onclick))
                .child(
                    div()
                        .absolute()
                        .top(px(2.0))
                        .left(px(if checked { 18.0 } else { 2.0 }))
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded(px(99.0))
                        .bg(palette.white)
                        .shadow_sm(),
                ),
        )
        .child(
            div()
                .text_size(crate::theme::font_px(13.0))
                .text_color(palette.sub)
                .child(label),
        )
        .into_any_element()
}

/// 18px 方形勾选框。
pub fn check_box(
    palette: &Palette,
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    aria: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let aria = aria.into();
    let mut element = div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(aria)
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .w(px(18.0))
        .h(px(18.0))
        .flex_none()
        .rounded(px(RADIUS_SM))
        .border(px(1.5))
        .border_color(if checked {
            palette.accent
        } else {
            palette.line_strong
        })
        .bg(if checked {
            palette.accent
        } else {
            transparent_black()
        })
        .flex()
        .items_center()
        .justify_center()
        .when(disabled, |this| this.opacity(0.55))
        .when(!disabled, |this| {
            this.cursor_pointer().on_click(handler(onclick))
        });
    if checked {
        element = element.child(icon(IconName::Check, palette.white, 11.0));
    }
    element.into_any_element()
}

/// 开关：40×24 的胶囊 + 16 的圆点，对齐 Windows 11 / dmrs。
///
/// 设置页用它而不是复选方框：方框是"多选里勾几个"，开关是"这个功能开没开"，
/// 设置页的行一律是后者。圆点用绝对定位，切换时位置一变就有滑动感。
pub fn switch_box(
    palette: &Palette,
    id: impl Into<ElementId>,
    on: bool,
    aria: impl Into<SharedString>,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let aria = aria.into();
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(aria)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .relative()
        .w(px(40.0))
        .h(px(24.0))
        .flex_none()
        .rounded(px(999.0))
        .bg(if on {
            palette.accent
        } else {
            palette.switch_off
        })
        .cursor_pointer()
        .on_click(handler(onclick))
        .child(
            div()
                .absolute()
                .top(px(4.0))
                .left(px(if on { 20.0 } else { 4.0 }))
                .w(px(16.0))
                .h(px(16.0))
                .rounded(px(999.0))
                // 圆点在两种主题下都是白的：深色下轨道是强调色，白点才有对比。
                .bg(palette.white),
        )
        .into_any_element()
}

/// 仅供整行可点击场景使用的复选方框（本身不接收点击）。
pub fn check_box_visual(palette: &Palette, checked: bool, disabled: bool) -> AnyElement {
    let mut element = div()
        .w(px(18.0))
        .h(px(18.0))
        .flex_none()
        .rounded(px(RADIUS_SM))
        .border(px(1.5))
        .border_color(if checked {
            palette.accent
        } else {
            palette.line_strong
        })
        .bg(if checked {
            palette.accent
        } else {
            transparent_black()
        })
        .flex()
        .items_center()
        .justify_center()
        .when(disabled, |this| this.opacity(0.55));
    if checked {
        element = element.child(icon(IconName::Check, palette.white, 11.0));
    }
    element.into_any_element()
}

/// 整块可点击的复选标签。
pub fn check_chip(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = label.into();
    let mut element = div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .h(px(34.0))
        .px(px(14.0))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(if checked {
            palette.accent
        } else {
            palette.line
        })
        .bg(if checked {
            palette.accent_softer
        } else {
            transparent_black()
        })
        .flex()
        .items_center()
        .gap(px(9.0))
        .text_size(crate::theme::font_px(13.0))
        .text_color(if checked { palette.text } else { palette.sub })
        .when(disabled, |this| this.opacity(0.5))
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(|style| style.border_color(palette.accent).text_color(palette.text))
                .on_click(handler(onclick))
        })
        .child(
            div()
                .w(px(17.0))
                .h(px(17.0))
                .flex_none()
                .rounded(px(RADIUS_SM))
                .border(px(1.5))
                .border_color(if checked {
                    palette.accent
                } else {
                    palette.line_strong
                })
                .bg(if checked {
                    palette.accent
                } else {
                    transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .child(if checked {
                    icon(IconName::Check, palette.white, 11.0).into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
        .child(label);
    if disabled {
        element = element.cursor_default();
    }
    element.into_any_element()
}

/// 数字步进器：−  value  ＋。
pub fn stepper(
    palette: &Palette,
    id: &'static str,
    value: impl Into<SharedString>,
    on_minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let step_button = |button_id: String, label: &'static str, onclick: ClickCallback| {
        div()
            .id(button_id)
            .role(Role::Button)
            .aria_label(label)
            .w(px(32.0))
            .h(px(34.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.panel)
            .cursor_pointer()
            .text_size(crate::theme::font_px(16.0))
            .text_color(palette.sub)
            .hover(|style| style.bg(palette.accent_soft).text_color(palette.accent))
            .on_click(move |event, window, cx| onclick(event, window, cx))
            .child(label)
    };
    div()
        .flex()
        .items_center()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(palette.line_strong)
        .bg(palette.card)
        .overflow_hidden()
        .child(step_button(format!("{id}-minus"), "−", Box::new(on_minus)))
        .child(
            div()
                .w(px(52.0))
                .h(px(34.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font_px(14.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(palette.text)
                .child(value.into()),
        )
        .child(step_button(format!("{id}-plus"), "＋", Box::new(on_plus)))
        .into_any_element()
}

/// 虚线拖放区。
pub fn dropzone(
    palette: &Palette,
    icon_name: IconName,
    icon_size: f32,
    main: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    actions: Vec<AnyElement>,
    min_height: f32,
) -> AnyElement {
    let sub = sub.into();
    div()
        .w_full()
        .min_h(px(min_height))
        .rounded(px(RADIUS_MD))
        .border(px(1.0))
        .border_dashed()
        .border_color(palette.line_strong)
        .bg(palette.panel)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .py(px(18.0))
        .child(icon(icon_name, palette.muted, icon_size))
        .child(
            div()
                .text_size(crate::theme::font_px(13.0))
                .text_color(palette.sub)
                .child(main.into()),
        )
        .when(!sub.is_empty(), |this| {
            this.child(
                div()
                    .text_size(crate::theme::font_px(12.0))
                    .text_color(palette.muted)
                    .child(sub),
            )
        })
        .when(!actions.is_empty(), |this| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .mt(px(6.0))
                    .children(actions),
            )
        })
        .into_any_element()
}

pub fn row_list() -> Div {
    // 弹窗内部已经是一张纸，行列表不再套第二层描边卡；
    // 行与行之间只用发丝线，保持和设置页一致的平面层级。
    div().w_full().flex().flex_col().overflow_hidden()
}

pub fn row_list_row(palette: &Palette, last: bool, fixed: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(16.0))
        .py(px(10.0))
        .min_h(px(44.0))
        .when(fixed, |this| this.bg(palette.panel))
        .when(!last, |this| this.border_b_1().border_color(palette.line))
        .when(!fixed, |this| {
            this.hover(|style| style.bg(palette.accent_softer))
        })
}

pub fn fixed_tag(palette: &Palette, text: impl Into<SharedString>) -> AnyElement {
    div()
        .h(px(20.0))
        .px(px(8.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(palette.line)
        .flex()
        .items_center()
        .text_size(crate::theme::font_px(11.0))
        .text_color(palette.muted)
        .child(text.into())
        .into_any_element()
}

/// 设置分组容器。
///
/// 只负责占满正文宽度，不预设排列方向：分组内既有纵向的行列表，也有
/// 横向的状态卡（图标 + 说明 + 操作），方向交给调用处决定。
/// 设置页本身是一张净白纸，分组不再叠第二层描边卡。
pub fn setting_card(_palette: &Palette) -> Div {
    div().w_full()
}

/// 设置分组标题：13/600 的暗字，比页面标题小两档。
///
/// 页面标题回答"你在哪"，分组标题回答"这一块讲什么"；两级不能同尺寸，
/// 否则整页只剩一堆同样重的文字块。左侧缩进 20 与分组内行文字对齐——
/// 设置分组已经平铺在纸上，标题再贴页边会读成页面级标题。
pub fn section_label(palette: &Palette, title: impl Into<SharedString>) -> AnyElement {
    div()
        .pl(px(20.0))
        .pt(px(2.0))
        .text_size(crate::theme::font_px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.sub)
        .child(title.into())
        .into_any_element()
}

/// 带标题 + 描述的开关行。
///
/// 排列照 Windows 11 / dmrs：**文字在左、开关在右**。`leading` 收在尾部而不是
/// 头部——把 18px 的复选方框放在标题前面，会让每行的文字起点参差不齐，
/// 整列读起来是散的。
pub fn option_row(
    palette: &Palette,
    last: bool,
    leading: AnyElement,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    tail: Option<AnyElement>,
) -> AnyElement {
    let description = description.into();
    let content = div()
        .flex()
        .items_center()
        .gap(px(24.0))
        .px(px(20.0))
        .py(px(13.0))
        .min_h(px(58.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(crate::theme::font_px(13.0))
                        .text_color(palette.text)
                        .child(title.into()),
                )
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(crate::theme::font_px(12.0))
                            .text_color(palette.muted)
                            .child(description),
                    )
                }),
        )
        .child(div().flex_shrink_0().child(leading))
        .when_some(tail, |this, tail| {
            this.child(div().flex_shrink_0().child(tail))
        });

    // 分隔线内缩 20，和文字左边缘对齐；拉满整卡宽会把一张卡读成上下两个格子。
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(content)
        .when(!last, |this| {
            this.child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line))
        })
        .into_any_element()
}

/// 设置行：左标题+说明，右控件。和 `option_row` 共用尺码。
pub fn setting_row(
    palette: &Palette,
    last: bool,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: AnyElement,
) -> AnyElement {
    option_row(palette, last, control, title, description, None)
}

/// 设置项卡片中的字段行：标签在左、控件在右，和 `option_row` 共用一套内距。
pub fn field_row(
    palette: &Palette,
    last: bool,
    label: impl Into<SharedString>,
    control: AnyElement,
) -> AnyElement {
    let content = div()
        .flex()
        .items_center()
        .gap(px(24.0))
        .px(px(20.0))
        .py(px(11.0))
        .min_h(px(52.0))
        .child(
            div()
                .w(px(140.0))
                .flex_none()
                .text_size(crate::theme::font_px(13.0))
                .text_color(palette.text)
                .child(label.into()),
        )
        .child(div().flex_1().min_w_0().flex().justify_end().child(control));

    div()
        .flex()
        .flex_col()
        .w_full()
        .child(content)
        .when(!last, |this| {
            this.child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line))
        })
        .into_any_element()
}

/// 弹窗框架：白色卡片、标题区、内容区、底部按钮。
/// 普通表单内容由整个内容区滚动。
#[allow(clippy::too_many_arguments)]
pub fn modal_shell(
    palette: &Palette,
    width: f32,
    max_height: f32,
    title: impl Into<SharedString>,
    subtitle: Option<String>,
    hint: Option<String>,
    body: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    modal_shell_impl(
        palette, width, max_height, title, subtitle, hint, body, footer, false, on_close,
    )
}

/// 列表型弹窗：内容区不滚动，列表自身填满可用高度并滚动，
/// 外框、表头与底部按钮保持不动。
#[allow(clippy::too_many_arguments)]
pub fn modal_shell_fill(
    palette: &Palette,
    width: f32,
    max_height: f32,
    title: impl Into<SharedString>,
    subtitle: Option<String>,
    hint: Option<String>,
    body: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    modal_shell_impl(
        palette, width, max_height, title, subtitle, hint, body, footer, true, on_close,
    )
}

#[allow(clippy::too_many_arguments)]
fn modal_shell_impl(
    palette: &Palette,
    width: f32,
    max_height: f32,
    title: impl Into<SharedString>,
    subtitle: Option<String>,
    hint: Option<String>,
    body: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    // true：内容自身是填满弹窗的滚动列表（只滚列表内部，外框/表头保持不动）；
    // false：普通表单内容，由整个内容区滚动。
    body_fill: bool,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let card = div().w(px(width));
    // 列表型弹窗使用固定可用高度，让列表自身填满并滚动；表单弹窗按内容收缩。
    let card = if body_fill {
        card.h(px(max_height))
    } else {
        card.max_h(px(max_height))
    };
    card.rounded(px(RADIUS_LG))
        // 对齐 dmrs：材质面 + elev_dialog，不描边；分层交给褪色舞台和遮罩。
        .bg(palette.popup)
        .shadow(elev_dialog(palette))
        .overflow_hidden()
        .flex()
        .flex_col()
        .p(px(20.0))
        .gap(px(12.0))
        .child(
            div()
                .relative()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(crate::theme::font_px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.text)
                                .child(title.into()),
                        )
                        .when_some(subtitle, |this, subtitle| {
                            this.child(
                                div()
                                    .text_size(crate::theme::font_px(13.0))
                                    .text_color(palette.sub)
                                    .child(subtitle),
                            )
                        })
                        .when_some(hint, |this, hint| {
                            this.child(
                                div()
                                    .text_size(crate::theme::font_px(12.0))
                                    .text_color(palette.muted)
                                    .child(hint),
                            )
                        }),
                )
                .child(
                    div()
                        .id("modal-close")
                        .role(Role::Button)
                        .aria_label("关闭")
                        .size(px(32.0))
                        .flex_none()
                        .rounded(px(RADIUS_MD))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(palette.muted)
                        .hover(|style| style.bg(palette.bad).text_color(palette.accent_text))
                        .on_click(on_close)
                        .child(Icon::new(IconName::X).size(px(11.0))),
                ),
        )
        .child(if body_fill {
            // 列表型弹窗：内容区不滚动，由列表自身滚动，外框与表头保持不动。
            div()
                .id("modal-body")
                .flex()
                .flex_col()
                .gap(px(12.0))
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .children(body)
        } else {
            // 普通表单：整块内容区滚动；子项保持自身高度，避免列表被压缩后裁掉。
            div()
                .id("modal-body")
                .flex()
                .flex_col()
                .gap(px(12.0))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(
                    body.into_iter()
                        .map(|child| div().w_full().flex_shrink_0().child(child)),
                )
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .flex_none()
                .children(footer),
        )
        .into_any_element()
}

/// 设置页右栏：可滚动正文。
///
/// **不再自带一张卡**：外层的设置页已经是一整张浮在 Mica 上的纸，这里再套
/// 一层 `floating_card` 会多出四条 paper_gap，正文被挤成内嵌的小方块。
/// 现在它只是卡片里的一栏，靠内距和最大宽度控排版。
pub fn settings_content(
    palette: &Palette,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    trailing: AnyElement,
    body: AnyElement,
) -> AnyElement {
    div()
        .id("settings-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .child(
            div()
                .w_full()
                .max_w(px(800.0))
                // 窗口拉宽时正文列居中，不会一边倒贴在导航边上
                .mx_auto()
                .px(px(28.0))
                .pt(px(22.0))
                .pb(px(40.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(page_head(palette, title, subtitle, trailing))
                .child(body),
        )
        .into_any_element()
}

/// 设置页的“可滚动主体 + 固定底部操作栏”布局。
pub fn settings_content_with_footer(
    palette: &Palette,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    trailing: AnyElement,
    body: AnyElement,
    footer: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(
            div()
                .id("settings-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .max_w(px(800.0))
                        .mx_auto()
                        .px(px(28.0))
                        .pt(px(22.0))
                        .pb(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(16.0))
                        .child(page_head(palette, title, subtitle, trailing))
                        .child(body),
                ),
        )
        .child(
            div()
                .flex_none()
                .w_full()
                .border_t_1()
                .border_color(palette.line)
                .child(
                    div()
                        .w_full()
                        .max_w(px(800.0))
                        .mx_auto()
                        .px(px(28.0))
                        .py(px(12.0))
                        .child(footer),
                ),
        )
        .into_any_element()
}
