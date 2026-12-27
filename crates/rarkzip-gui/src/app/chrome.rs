use crate::app::*;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::Icon;
use gpui_kit::component::{Disableable, Sizable};

impl MainView {
    pub(crate) fn render_top_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        // 二级页面（设置 / 任务中心 / 密码管理器）把标题栏让给「返回 + 页面名」，
        // 归档工具栏在这一层没有意义；返回后工具栏自然回来。
        if self.page != Page::Main {
            return self.render_secondary_page_bar(window, cx);
        }
        let has_archive = self.archive.is_some();
        let running = self.running_tasks();
        let hidden_buttons = self.settings.general.hidden_toolbar_buttons.clone();
        let show_button = |key: &str| !hidden_buttons.iter().any(|hidden| hidden == key);
        // 图标与栏高固定：16px 图标 + 32px 点击区 + 48px 栏高。
        // 让用户逐像素调这三项，只会让标题栏在每个人机器上长得不一样。
        let toolbar_icon_size = crate::components::TOOLBAR_ICON_SIZE;
        let toolbar_height = crate::components::TITLEBAR_HEIGHT;

        // 变体是 `Copy`，在建闭包前算好：闭包不能捕获 `cx`，
        // 否则后面的 on_click 再借用 `cx` 会和它冲突。
        let icon_variant = ButtonCustomVariant::new(cx)
            .color(gpui_kit::Hsla {
                a: 0.0,
                ..palette.text
            })
            .foreground(palette.text)
            .hover(palette.hover_strong)
            .active(palette.hover);
        let icon_button = |id: &'static str, name: IconName, tip: &'static str| {
            let tip = self.localized(tip);
            Button::new(id)
                .child(icon(name, palette.text, toolbar_icon_size))
                .custom(icon_variant)
                .small()
                .w(px(crate::components::ICON_BUTTON_SIZE))
                .h(px(crate::components::ICON_BUTTON_HEIGHT))
                .accessibility_label(tip)
                .tooltip(tip)
        };
        let extract = Button::new("top-extract")
            .child(icon(IconName::Download, palette.accent, toolbar_icon_size))
            .small()
            .w(px(crate::components::ICON_BUTTON_SIZE))
            .h(px(crate::components::ICON_BUTTON_HEIGHT))
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(palette.accent_soft)
                    .foreground(palette.accent)
                    .hover(palette.accent_soft)
                    .active(palette.accent_soft),
            )
            .tooltip(self.localized("解压 (Ctrl+E)"))
            .accessibility_label(self.localized("解压 (Ctrl+E)"));
        let extract = if has_archive {
            extract
                .on_click(cx.listener(|this, _, window, cx| this.start_extract_smart(window, cx)))
        } else {
            extract.disabled(true).opacity(0.5)
        };

        let task_icon = div()
            .relative()
            .child(
                icon_button("top-tasks", IconName::ClipboardList, "任务中心").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.page = Page::Tasks;
                        cx.notify();
                    }),
                ),
            )
            .when(running > 0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .right(px(1.0))
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded(px(99.0))
                        .bg(palette.accent)
                        .text_color(palette.accent_text)
                        .text_size(crate::theme::font_px(9.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(running.to_string()),
                )
            });

        let left = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .h_full()
            .child(
                icon_button("top-menu", IconName::Menu, tr(self.language, "主菜单")).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.archive_menu = None;
                        if this.menu_open {
                            this.close_app_menu();
                        } else {
                            this.menu_open = true;
                            this.menu_submenu = None;
                            this.menu_hover_serial = this.menu_hover_serial.wrapping_add(1);
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                icon_button("top-new", IconName::Plus, "新建压缩包 (Ctrl+N)").on_click(
                    cx.listener(|this, _, window, cx| this.open_new_archive_modal(window, cx)),
                ),
            )
            .child(
                icon_button("top-open", IconName::FolderOpen, "打开压缩包 (Ctrl+O)")
                    .on_click(cx.listener(|this, _, window, cx| this.open_file_dialog(window, cx))),
            )
            .child(extract)
            .when(show_button("add"), |this| {
                this.child(
                    icon_button("top-add", IconName::SquarePlus, "添加文件到压缩包")
                        .disabled(!has_archive)
                        .opacity(if has_archive { 1.0 } else { 0.5 })
                        .on_click(cx.listener(|this, _, _, cx| this.add_files_to_archive(cx))),
                )
            })
            .when(show_button("test"), |this| {
                this.child(
                    icon_button("top-test", IconName::ShieldCheck, "测试完整性 (Ctrl+T)")
                        .disabled(!has_archive)
                        .opacity(if has_archive { 1.0 } else { 0.5 })
                        .on_click(cx.listener(|this, _, window, cx| this.start_verify(window, cx))),
                )
            })
            .when(show_button("scan"), |this| {
                this.child(
                    icon_button("top-scan", IconName::ScanSearch, "AMSI 扫描恶意软件")
                        .disabled(!has_archive)
                        .opacity(if has_archive { 1.0 } else { 0.5 })
                        .on_click(cx.listener(|this, _, _, cx| this.scan_current_archive(cx))),
                )
            })
            .when(show_button("hash"), |this| {
                this.child(
                    icon_button("top-hash", IconName::Hash, "文件哈希 (Ctrl+H)")
                        .on_click(cx.listener(|this, _, _, cx| this.open_hash_modal(cx))),
                )
            })
            .when(show_button("delete"), |this| {
                this.child(
                    icon_button("top-delete", IconName::Trash, "删除选中条目 (Del)")
                        .disabled(!has_archive || self.selected.is_none())
                        .opacity(if has_archive && self.selected.is_some() {
                            1.0
                        } else {
                            0.5
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.delete_selected_entry(cx))),
                )
            })
            .child(
                icon_button("top-settings", IconName::Settings, "设置 (F5)").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.page = Page::Settings;
                        cx.notify();
                    },
                )),
            )
            .when(show_button("encoding"), |this| {
                this.child(
                    self.track_dropdown(
                        DropdownKind::TopCodepage,
                        icon_button("top-encoding", IconName::Globe, "文本编码")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_dropdown(DropdownKind::TopCodepage, cx);
                            }))
                            .into_any_element(),
                        cx,
                    ),
                )
            });

        let controls = if self.custom_titlebar {
            let max_icon = if window.is_maximized() {
                IconName::Copy
            } else {
                IconName::Square
            };
            Some(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .gap(px(crate::components::WIN_CONTROL_GAP))
                    .child(self.window_control(
                        "win-min",
                        IconName::Minus,
                        WindowControlArea::Min,
                        false,
                    ))
                    .child(self.window_control("win-max", max_icon, WindowControlArea::Max, false))
                    .child(self.window_control(
                        "win-close",
                        IconName::X,
                        WindowControlArea::Close,
                        true,
                    ))
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .h(px(toolbar_height))
            .pl(px(12.0))
            // 自绘标题栏时在 × 后面留 8px：贴到窗口边上，× 的圆角会和窗口圆角
            // 挤在一起，看着像被切掉一块。
            .pr(px(if self.custom_titlebar { 8.0 } else { 12.0 }))
            // 不再有独立底色和下边框：窗口是一个整体，工具栏透出材质。
            .child(left)
            .child(div().flex_1().h_full().when(self.custom_titlebar, |this| {
                this.window_control_area(WindowControlArea::Drag)
            }))
            .child(task_icon)
            .child(
                icon_button("top-theme", IconName::Contrast, "切换浅色/暗色主题")
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
            .when_some(controls, |this, controls| this.child(controls))
            .into_any_element()
    }

    /// 顶栏与功能标题栏共用的中性图标按钮。
    ///
    /// 不用 `.ghost()`：gpui-component 的 Ghost 悬停铺的是**整块强调色**，
    /// 一排图标按下去会整片泛蓝，和 dmrs 的"墨洗"完全不是一回事。
    pub(crate) fn chrome_icon_button(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        name: IconName,
        tip: &'static str,
    ) -> Button {
        let palette = self.palette;
        let tip = self.localized(tip);
        Button::new(id)
            .child(icon(
                name,
                palette.text,
                crate::components::TOOLBAR_ICON_SIZE,
            ))
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(gpui_kit::Hsla {
                        a: 0.0,
                        ..palette.text
                    })
                    .foreground(palette.text)
                    .hover(palette.hover_strong)
                    .active(palette.hover),
            )
            .small()
            .w(px(crate::components::ICON_BUTTON_SIZE))
            .h(px(crate::components::ICON_BUTTON_HEIGHT))
            .accessibility_label(tip)
            .tooltip(tip)
    }

    /// 主窗口的二级页面标题栏：返回 + 页面名。
    fn render_secondary_page_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let max_icon = if window.is_maximized() {
            IconName::Copy
        } else {
            IconName::Square
        };
        let controls = self.custom_titlebar.then(|| {
            div()
                .flex()
                .items_center()
                .h_full()
                .gap(px(crate::components::WIN_CONTROL_GAP))
                .child(self.window_control(
                    "win-min",
                    IconName::Minus,
                    WindowControlArea::Min,
                    false,
                ))
                .child(self.window_control("win-max", max_icon, WindowControlArea::Max, false))
                .child(self.window_control(
                    "win-close",
                    IconName::X,
                    WindowControlArea::Close,
                    true,
                ))
                .into_any_element()
        });

        div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .h(px(crate::components::TITLEBAR_HEIGHT))
            .pl(px(12.0))
            .pr(px(if self.custom_titlebar { 8.0 } else { 12.0 }))
            .child(
                self.chrome_icon_button(cx, "page-back", IconName::ArrowLeft, "返回")
                    .on_click(cx.listener(|this, _, window, cx| this.close_page(window, cx))),
            )
            .child(
                div()
                    .px(px(8.0))
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font_px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text)
                    .child(self.page.title(self.language)),
            )
            .child(div().flex_1().h_full().when(self.custom_titlebar, |this| {
                this.window_control_area(WindowControlArea::Drag)
            }))
            .child(
                self.chrome_icon_button(cx, "top-theme", IconName::Contrast, "切换浅色/暗色主题")
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
            )
            .when_some(controls, |this, controls| this.child(controls))
            .into_any_element()
    }

    fn window_control(
        &self,
        id: &'static str,
        icon_name: IconName,
        area: WindowControlArea,
        danger: bool,
    ) -> AnyElement {
        let palette = self.palette;
        let size = crate::components::WIN_CONTROL_SIZE;
        let control = div()
            .id(id)
            .w(px(size))
            .h(px(size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .rounded(px(8.0))
            // 窗口按钮是背景，不该和工具栏图标抢注意力，所以常态压到 `sub`。
            .text_color(palette.sub)
            .when(danger, |this| {
                // 关闭悬停整块铺红，图标转深色（暗色下 white 会糊在浅红上，
                // 所以用 accent_text 这一档"在强调色之上的字色"）。
                this.hover(|style| style.bg(palette.bad).text_color(palette.accent_text))
            })
            .when(!danger, |this| {
                this.hover(|style| style.bg(palette.hover_strong))
            })
            .window_control_area(area)
            .child(Icon::new(icon_name).size(px(crate::components::TOOLBAR_ICON_SIZE)));

        #[cfg(not(target_os = "windows"))]
        let control = control.on_click(move |_, window, _| match area {
            WindowControlArea::Min => window.minimize_window(),
            WindowControlArea::Max => window.zoom_window(),
            WindowControlArea::Close => window.remove_window(),
            WindowControlArea::Drag => {}
        });
        control.into_any_element()
    }

    /// 独立功能窗口的自绘标题栏（仅在“使用自定义标题栏”开启时渲染）。
    ///
    /// 页签和页面级动作直接放进标题栏：窗口本身只有一个工作区，
    /// 页内再起一行大页签会把标题栏和内容割成两层。
    pub(crate) fn render_feature_titlebar(
        &mut self,
        feature: FeatureWindow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let language = self.language;
        let max_icon = if window.is_maximized() {
            IconName::Copy
        } else {
            IconName::Square
        };
        let tabs = match feature {
            FeatureWindow::Crypt => Some(self.crypt_tabs_bar(cx)),
            FeatureWindow::Signature => Some(self.signature_tabs_bar(cx)),
            _ => None,
        };
        let has_tabs = tabs.is_some();
        let actions = match feature {
            FeatureWindow::Signature => self.signature_titlebar_actions(cx),
            _ => Vec::new(),
        };

        let title_block = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_w_0()
            .h_full()
            .window_control_area(WindowControlArea::Drag)
            .when(!has_tabs, |this| this.flex_1())
            .child(icon(
                feature.icon(),
                palette.accent,
                crate::theme::TITLEBAR_ICON_SIZE,
            ))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font_px(crate::theme::TITLEBAR_FONT_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text)
                    .child(feature.title_for(language)),
            );

        let mut bar = div()
            .flex()
            .items_center()
            .h(px(crate::theme::TITLEBAR_HEIGHT))
            .pl(px(12.0))
            .pr(px(8.0))
            .gap(px(2.0));
        if has_tabs {
            bar = bar
                .child(div().flex_none().child(title_block))
                .child(div().ml(px(10.0)).child(tabs.unwrap()))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                );
        } else {
            bar = bar.child(div().flex().flex_1().h_full().child(title_block));
        }
        if !actions.is_empty() {
            bar = bar.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .ml(px(6.0))
                    .children(actions),
            );
        }
        bar.child(
            div()
                .flex()
                .items_center()
                .h_full()
                .gap(px(crate::components::WIN_CONTROL_GAP))
                .child(self.window_control(
                    "feature-win-min",
                    IconName::Minus,
                    WindowControlArea::Min,
                    false,
                ))
                .child(self.window_control(
                    "feature-win-max",
                    max_icon,
                    WindowControlArea::Max,
                    false,
                ))
                .child(self.window_control(
                    "feature-win-close",
                    IconName::X,
                    WindowControlArea::Close,
                    true,
                )),
        )
        .into_any_element()
    }

    pub(crate) fn render_address_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let current = self.current_dir.clone();
        let segments: Vec<String> = current
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(ToString::to_string)
            .collect();

        let mut crumb = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .flex_1()
            .min_w_0()
            .h(px(crate::components::CONTROL_HEIGHT))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(palette.panel)
            .border_1()
            .border_color(palette.line)
            .overflow_hidden()
            .child(icon(IconName::Folder, palette.sub, 16.0));

        if let Some(archive) = &self.archive {
            let archive_name = archive
                .path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| self.localized("归档").to_string());
            crumb = crumb.child(
                div()
                    .id("crumb-root")
                    .text_size(crate::theme::font_px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.accent)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate_to(String::new(), cx);
                    }))
                    .child(archive_name),
            );
            for (index, segment) in segments.iter().enumerate() {
                let target = segments[..=index].join("/");
                crumb = crumb.child(div().text_color(palette.sub).child("▸"));
                crumb = crumb.child(
                    div()
                        .id(format!("crumb-{index}"))
                        .text_size(crate::theme::font_px(13.0))
                        .text_color(palette.text)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate_to(target.clone(), cx);
                        }))
                        .child(segment.clone()),
                );
            }
            crumb = crumb.child(div().text_color(palette.sub).child("▸"));
        } else {
            crumb = crumb.child(
                div()
                    .text_size(crate::theme::font_px(13.0))
                    .text_color(palette.sub)
                    .child(tr(self.language, "未打开归档")),
            );
        }

        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            // 40 高：30 的地址栏控件上下各留 5。原先 48 让标题栏和地址栏
            // 之间空出 9px，读起来像多了一条横带。
            .h(px(40.0))
            .px(px(10.0))
            .font_family(crate::theme::ui_font_family())
            // 地址栏沉进窗口壳，不再有独立底色与下边框。
            .child(
                Button::new("addr-up")
                    .child(icon(IconName::ArrowUpToLine, palette.sub, 18.0))
                    .ghost()
                    .small()
                    .w(px(crate::components::ICON_BUTTON_SIZE))
                    .h(px(crate::components::CONTROL_HEIGHT))
                    .tooltip(self.localized("上级目录 (Backspace)"))
                    .disabled(current.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.go_up(cx))),
            )
            .child(crumb)
            .child(
                div()
                    .w(px(320.0))
                    .flex_shrink_0()
                    .child(crate::components::input_box(
                        &palette,
                        &self.search,
                        window,
                        cx,
                        Input::new(&self.search)
                            .text_size(crate::theme::font_px(13.5))
                            .cleanable(true)
                            .prefix(icon(IconName::Search, palette.sub, 16.0)),
                    )),
            )
            .into_any_element()
    }

    pub(crate) fn render_main(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.archive.is_none() {
            return self.render_start_page(cx);
        }
        let palette = self.palette;
        let center = match self.file_view {
            FileViewMode::List => {
                let table_width = self.table_width();
                let list_header = self.render_list_header(cx);
                let entry_list = self.render_entry_list(window, cx);
                // 虚拟列表不维护句柄的内容尺寸，滚动条需要自己算总高度。
                let list_content_height = self
                    .row_sizes
                    .iter()
                    .map(|row| row.height.as_f32())
                    .sum::<f32>();
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    // 竖向滚动条挂在横向滚动容器外面：列宽超出窗口时它仍然
                    // 贴在可视区右边缘，不会跟着表格被推到屏幕外。
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .id("table-hscroll")
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .min_w_0()
                                    .overflow_x_scroll()
                                    // 仅横向容器：垂直滚轮交给内部虚拟列表，避免被本容器
                                    // 转换为横向滚动（此前滚轮会左右移动文件列表）。
                                    .restrict_scroll_to_axis()
                                    .track_scroll(&self.table_scroll)
                                    // 滚轮/Shift+滚轮改变偏移后通知底部自定义滚动条同步。
                                    .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| cx.notify()))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                            this.open_archive_context_menu(
                                                None,
                                                event.position.x.as_f32(),
                                                event.position.y.as_f32(),
                                                cx,
                                            );
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w(px(table_width))
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_h_0()
                                            .child(list_header)
                                            .child(entry_list),
                                    ),
                            )
                            .child(design::v_scrollbar_sized(
                                "file-list-scrollbar",
                                &self.list_scroll,
                                &palette,
                                Some(list_content_height),
                            )),
                    )
                    .child(self.render_horizontal_scrollbar(&palette, cx))
                    .child(self.render_comment_panel(cx))
                    .into_any_element()
            }
            FileViewMode::Icons => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(self.render_icon_grid(window, cx))
                .child(self.render_comment_panel(cx))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            // 三栏内容是一张贴着标题栏的纸：左右和下留 paper_gap，顶部不留缝。
            .child(
                design::floating_card(&palette)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .min_w_0()
                    // 卡头横跨整张纸：面板开关、关闭、对象数和视图切换都是
                    // 整卡的全局动作，不该只压在文件列表这一列上方。
                    .child(self.render_file_toolbar(window, cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .child(self.render_tree_panel(cx))
                            .child(center)
                            .child(self.render_preview_panel(cx)),
                    ),
            )
            .into_any_element()
    }
}
