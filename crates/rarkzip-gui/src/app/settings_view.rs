use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use rarkzip_engine::{ArchiveFormat, Codepage, HashAlgorithm, Settings};

use crate::app::impls::ui::level_label;
use crate::app::*;
use crate::design;
use crate::theme::{Palette, ThemeMode};

impl MainView {
    pub(crate) fn localized(&self, text: &'static str) -> &'static str {
        crate::i18n::tr(self.language, text)
    }

    pub(crate) fn render_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let page = self.settings_page;

        // 导航是纸的左边一栏，不是另一张卡：不铺底、不描边。
        // 宽度 208 是 dmrs 的那一档：再窄分类名会被截，再宽正文列就窄了。
        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .w(px(208.0))
            .flex_none()
            .h_full()
            .px(px(8.0))
            .py(px(8.0));
        // 分类分组：十个平铺的条目读起来是一串等重的清单，分组之后才有"章"的概念。
        const GROUPS: [(usize, &str); 4] = [
            (0, "基本"),
            (3, "压缩与解压"),
            (6, "外观与安全"),
            (8, "其他"),
        ];
        for (index, item) in SettingsPage::NAV_ORDER.into_iter().enumerate() {
            if let Some((_, group)) = GROUPS.iter().find(|(start, _)| *start == index) {
                nav = nav.child(
                    div()
                        .h(px(26.0))
                        .px(px(10.0))
                        .mt(px(if index == 0 { 0.0 } else { 10.0 }))
                        .flex()
                        .items_center()
                        .text_size(crate::theme::font_px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.muted)
                        .child(crate::i18n::tr(self.language, group)),
                );
            }
            let selected = item == page;
            nav = nav.child(
                div()
                    .id(format!("settings-nav-{index}"))
                    .role(Role::Button)
                    .aria_label(item.label(self.language))
                    .h(px(34.0))
                    .px(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .text_size(crate::theme::font_px(13.0))
                    // 选中用中性墨洗，不给强调色底：设置页里强调色只留给主按钮和
                    // 已开启的开关。也不加粗——字重一变字宽就变，切分类时整列会抖。
                    .when(selected, |this| {
                        this.bg(palette.selection).text_color(palette.text)
                    })
                    .when(!selected, |this| {
                        this.text_color(palette.sub)
                            .hover(|style| style.bg(palette.hover).text_color(palette.text))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_page = item;
                        this.settings.ui.settings_page = SettingsPage::ALL
                            .iter()
                            .position(|candidate| *candidate == item)
                            .unwrap_or(0);
                        this.save_settings();
                        cx.notify();
                    }))
                    .child(icon(
                        settings_page_icon(item),
                        if selected {
                            palette.text
                        } else {
                            palette.muted
                        },
                        15.0,
                    ))
                    .child(item.label(self.language)),
            );
        }

        let mut footer = None;
        let body = match page {
            SettingsPage::General => self.settings_general(cx),
            SettingsPage::Associations => {
                footer = Some(self.associations_footer(cx));
                self.settings_associations(cx)
            }
            SettingsPage::ContextMenu => self.settings_context_menu(cx),
            SettingsPage::Extraction => self.settings_extraction(cx),
            SettingsPage::Compression => self.settings_compression(window, cx),
            SettingsPage::View => self.settings_view(window, cx),
            SettingsPage::Security => self.settings_security(cx),
            SettingsPage::Advanced => self.settings_advanced(cx),
            SettingsPage::Language => self.settings_language(cx),
            SettingsPage::Hash => self.settings_hash(cx),
        };

        // 返回由标题栏的「← 返回」负责：设置页里的所有改动都是即时保存的，
        // 页内再放一个"完成"只会在页面右上角多一块强调色。
        let trailing = if page == SettingsPage::Associations {
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(design::link_action(
                    "assoc-open-settings",
                    self.localized("Windows - 设置默认程序"),
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        if let Err(error) = open::that("ms-settings:defaultapps") {
                            this.show_toast(
                                crate::i18n::tr_fmt(
                                    this.language,
                                    "无法打开系统设置：{}",
                                    &[&error],
                                ),
                                ToastKind::Error,
                                cx,
                            );
                        }
                    }),
                ))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let content = if let Some(footer) = footer {
            design::settings_content_with_footer(
                &palette,
                page.label(self.language),
                settings_page_subtitle(page, self.language),
                trailing,
                body,
                footer,
            )
        } else {
            design::settings_content(
                &palette,
                page.label(self.language),
                settings_page_subtitle(page, self.language),
                trailing,
                body,
            )
        };

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .size_full()
            .min_w_0()
            // 设置页不再铺整张纸：导航直接落在 Mica 上，正文只让分组白卡浮起来。
            // 标题栏、导航和卡片之间的留白都能透出材质。
            .child(nav)
            .child(content)
            .into_any_element()
    }

    fn settings_general(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let esc = self.settings.general.esc_closes_window;
        let grid = self.settings.general.show_grid_lines;
        let history = self.settings.advanced.history;
        let single_click = self.settings.general.single_click_open;
        let full_row = self.settings.general.full_row_select;

        let card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-esc-close",
                    self.localized("Esc 关闭窗口"),
                    esc,
                    |settings, value| settings.general.esc_closes_window = value,
                    cx,
                ),
                self.localized("Esc 关闭窗口"),
                self.localized("按下 Esc 直接关闭当前窗口"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-grid-lines",
                    self.localized("文件列表显示网格线"),
                    grid,
                    |settings, value| settings.general.show_grid_lines = value,
                    cx,
                ),
                self.localized("文件列表显示网格线"),
                self.localized("在条目之间绘制分隔线"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-history",
                    self.localized("记住最近打开文件"),
                    history,
                    |settings, value| settings.advanced.history = value,
                    cx,
                ),
                self.localized("记住最近打开文件"),
                self.localized("在开始页下拉菜单中显示最近打开的文件（最多 5 个）"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-single-click",
                    self.localized("单击打开文件"),
                    single_click,
                    |settings, value| settings.general.single_click_open = value,
                    cx,
                ),
                self.localized("单击打开文件"),
                self.localized("关闭时使用双击打开，避免误触"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-full-row",
                    self.localized("整行选中"),
                    full_row,
                    |settings, value| settings.general.full_row_select = value,
                    cx,
                ),
                self.localized("整行选中"),
                self.localized("点击行内任意位置选中条目"),
                None,
            ))
            .child(design::option_row(
                &palette,
                true,
                div().w(px(18.0)).flex_none().into_any_element(),
                self.localized("工具栏按钮"),
                self.localized("隐藏不常用的按钮，保留核心工作流"),
                Some(
                    design::secondary_icon_action(
                        &palette,
                        "settings-toolbar-buttons",
                        self.localized("工具栏按钮…"),
                        IconName::SlidersHorizontal,
                        palette.text,
                        cx.listener(|this, _, _, cx| {
                            this.open_toolbar_settings(cx);
                        }),
                    )
                    .into_any_element(),
                ),
            ));

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("行为")))
            .child(card)
            .into_any_element()
    }

    fn settings_extraction(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let smart = self.settings.extraction.smart;
        let parallel = self.settings.extraction.parallel;
        let nested = self.settings.extraction.nested_enabled;
        let depth = self.settings.extraction.nested_depth.clamp(1, 9);
        let memory = self.settings.extraction.max_memory_mb;
        let codepage = Codepage::from_name(&self.settings.extraction.default_codepage);

        let smart_row = design::option_row(
            &palette,
            false,
            design::switch_box(
                &palette,
                "settings-smart",
                smart,
                self.localized("智能解压"),
                cx.listener(|this, _, _, cx| {
                    this.settings.extraction.smart = !this.settings.extraction.smart;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            self.localized("智能解压"),
            self.localized("无独立根目录时自动建同名文件夹"),
            None,
        );
        let parallel_row = design::option_row(
            &palette,
            false,
            design::switch_box(
                &palette,
                "settings-parallel",
                parallel,
                self.localized("并行解压"),
                cx.listener(|this, _, _, cx| {
                    this.settings.extraction.parallel = !this.settings.extraction.parallel;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            self.localized("并行解压"),
            self.localized("多核同时处理多个压缩包"),
            None,
        );
        let nested_row = design::option_row(
            &palette,
            true,
            design::switch_box(
                &palette,
                "settings-nested",
                nested,
                self.localized("递归展开嵌套压缩包"),
                cx.listener(|this, _, _, cx| {
                    this.settings.extraction.nested_enabled =
                        !this.settings.extraction.nested_enabled;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            self.localized("递归展开嵌套压缩包"),
            self.localized("解压结果中的压缩包继续自动展开"),
            None,
        );
        let toggle_card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(smart_row)
            .child(parallel_row)
            .child(nested_row);

        let depth_stepper = design::stepper(
            &palette,
            "settings-depth",
            depth.to_string(),
            cx.listener(move |this, _, _, cx| {
                this.settings.extraction.nested_enabled = true;
                this.settings.extraction.nested_depth = depth.saturating_sub(1).max(1);
                this.save_settings();
                cx.notify();
            }),
            cx.listener(move |this, _, _, cx| {
                this.settings.extraction.nested_enabled = true;
                this.settings.extraction.nested_depth = (depth + 1).min(9);
                this.save_settings();
                cx.notify();
            }),
        );

        let memory_control = self.setting_select(
            "settings-memory",
            memory_label(memory),
            130.0,
            DropdownKind::SettingsMemory,
            cx,
        );
        let codepage_control = self.setting_select(
            "settings-codepage",
            self.localized(codepage.label()).to_string(),
            170.0,
            DropdownKind::SettingsCodepage,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("解压行为")))
            .child(toggle_card)
            .child(design::section_label(
                &palette,
                self.localized("资源与编码"),
            ))
            .child(
                design::setting_card(&palette)
                    .flex()
                    .flex_col()
                    .child(design::field_row(
                        &palette,
                        false,
                        self.localized("嵌套展开深度"),
                        depth_stepper,
                    ))
                    .child(design::field_row(
                        &palette,
                        false,
                        self.localized("解压内存上限"),
                        memory_control,
                    ))
                    .child(design::field_row(
                        &palette,
                        true,
                        self.localized("文件名代码页"),
                        codepage_control,
                    )),
            )
            .into_any_element()
    }

    fn settings_compression(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let include_root = self.settings.compression.include_root;
        let test_after = self.settings.compression.test_after;
        let level = self.settings.compression.default_level.min(9);
        let format = ArchiveFormat::from_name(&self.settings.compression.default_format)
            .filter(|format| format.can_create())
            .unwrap_or(ArchiveFormat::Zip);

        let level_control = self.setting_select(
            "settings-default-level",
            format!("{level} · {}", self.localized(level_label(level))),
            150.0,
            DropdownKind::SettingsLevel,
            cx,
        );
        let format_control = self.setting_select(
            "settings-default-format",
            format.label().to_string(),
            150.0,
            DropdownKind::SettingsFormat,
            cx,
        );

        let toggles = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-include-root",
                    self.localized("包含顶层文件夹"),
                    include_root,
                    |settings, value| settings.compression.include_root = value,
                    cx,
                ),
                self.localized("包含顶层文件夹"),
                self.localized("压缩时保留所选目录本身"),
                None,
            ))
            .child(design::option_row(
                &palette,
                true,
                self.setting_check_box(
                    "settings-test-after",
                    self.localized("压缩完成后自动测试"),
                    test_after,
                    |settings, value| settings.compression.test_after = value,
                    cx,
                ),
                self.localized("压缩完成后自动测试"),
                self.localized("创建后逐条校验 CRC"),
                None,
            ));

        let fields = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::field_row(
                &palette,
                false,
                self.localized("默认压缩级别"),
                level_control,
            ))
            .child(design::field_row(
                &palette,
                false,
                self.localized("默认格式"),
                format_control,
            ))
            .child(
                div()
                    .px(px(20.0))
                    .py(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(design::field_label(
                                &palette,
                                self.localized("默认排除规则"),
                            ))
                            .child(design::link_action(
                                "settings-exclude-reset",
                                self.localized("重置"),
                                &palette,
                                cx.listener(|this, _, window, cx| {
                                    let default = rarkzip_engine::settings::DEFAULT_EXCLUDE;
                                    this.settings.compression.exclude = default.to_string();
                                    this.settings_exclude_input.update(cx, |state, cx| {
                                        state.set_value(default, window, cx);
                                    });
                                    this.save_settings();
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(crate::components::input_box(
                        &palette,
                        &self.settings_exclude_input,
                        window,
                        cx,
                        Input::new(&self.settings_exclude_input).text_size(crate::theme::body()),
                    ))
                    .child(
                        div()
                            .text_size(crate::theme::font_px(12.0))
                            .text_color(palette.muted)
                            .child(
                                self.localized("支持 ; 或 , 分隔多个规则；新建压缩时可逐次覆盖。"),
                            ),
                    ),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("压缩选项")))
            .child(toggles)
            .child(design::section_label(&palette, self.localized("默认参数")))
            .child(fields)
            .into_any_element()
    }

    fn settings_view(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let preview = self.settings.view.preview_enabled;
        let tree = self.settings.view.show_tree;
        let comment = self.settings.view.show_comment;
        let theme_mode = ThemeMode::from_setting(&self.settings.view.theme);
        let skin = self.skin;

        let theme_control = self.setting_select(
            "settings-view-theme",
            crate::i18n::tr(self.language, theme_mode.label()).to_string(),
            150.0,
            DropdownKind::SettingsTheme,
            cx,
        );
        let custom_accent = crate::theme::parse_hex_color(&self.settings.view.theme_accent);
        let custom_mode = self.accent_customizing;
        let accent_label = match custom_accent {
            Some(hex) => format!("#{hex:06X}"),
            None => skin.label(self.language).to_string(),
        };
        let mut accent_dots = div().flex().items_center().gap(px(8.0));
        for preset in crate::theme::Skin::ALL {
            let selected = !custom_mode && preset == skin;
            accent_dots = accent_dots.child(accent_dot(
                &palette,
                format!("settings-accent-{}", preset.as_setting()),
                Some(preset.accent_hex(palette.dark)),
                preset.label(self.language),
                selected,
                cx.listener(move |this, _, window, cx| this.set_skin(preset, window, cx)),
            ));
        }
        accent_dots = accent_dots.child(accent_dot(
            &palette,
            "settings-accent-custom".to_string(),
            custom_accent,
            self.localized("自定义颜色"),
            custom_mode,
            cx.listener(|this, _, window, cx| {
                this.accent_customizing = true;
                // 自定义色以当前皮肤的实际强调色为种子，用户接着改比自己猜
                // 一个色值快；已有自定义值时保留输入框里的内容。
                if this.settings.view.theme_accent.is_empty() {
                    let seed = this.skin.accent_hex(this.palette.dark);
                    let text = format!("#{seed:06X}");
                    this.accent_input.update(cx, |state, cx| {
                        state.set_value(text.clone(), window, cx);
                    });
                    this.apply_accent_text(text, cx);
                }
                cx.notify();
            }),
        ));
        let accent_block = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(20.0))
            .py(px(14.0))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(crate::theme::font_px(13.0))
                                    .text_color(palette.text)
                                    .child(self.localized("强调色")),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font_px(12.0))
                                    .text_color(palette.muted)
                                    .child(
                                        self.localized("选中行、开关、进度条与焦点边框使用的颜色"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .font_family("Cascadia Mono")
                            .text_size(crate::theme::font_px(11.5))
                            .text_color(palette.muted)
                            .child(accent_label),
                    ),
            )
            .child(accent_dots)
            .when(custom_mode, |this| {
                this.child(div().w(px(180.0)).child(crate::components::input_box(
                    &palette,
                    &self.accent_input,
                    window,
                    cx,
                    Input::new(&self.accent_input).text_size(crate::theme::body()),
                )))
            });

        let custom_titlebar = self.settings.view.use_custom_titlebar;
        let toggles = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-custom-titlebar",
                    self.localized("使用自定义标题栏"),
                    custom_titlebar,
                    |settings, value| settings.view.use_custom_titlebar = value,
                    cx,
                ),
                self.localized("使用自定义标题栏"),
                self.localized("关闭后使用系统标题栏；新窗口立即生效，当前窗口重启后生效"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-preview",
                    self.localized("显示图像预览面板"),
                    preview,
                    |settings, value| settings.view.preview_enabled = value,
                    cx,
                ),
                self.localized("显示图像预览面板"),
                self.localized("在右侧显示选中图像的预览"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-tree",
                    self.localized("显示树形导航"),
                    tree,
                    |settings, value| settings.view.show_tree = value,
                    cx,
                ),
                self.localized("显示树形导航"),
                self.localized("显示左侧目录树导航"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-comment",
                    self.localized("显示注释面板"),
                    comment,
                    |settings, value| settings.view.show_comment = value,
                    cx,
                ),
                self.localized("显示注释面板"),
                self.localized("显示归档注释面板"),
                None,
            ));

        let fields = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::field_row(
                &palette,
                false,
                crate::i18n::tr(self.language, "外观"),
                theme_control,
            ))
            .child(accent_block);

        let columns = design::setting_card(&palette)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.0))
            .px(px(20.0))
            .py(px(12.0))
            .min_h(px(58.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(crate::theme::font_px(13.5))
                            .text_color(palette.text)
                            .child(crate::i18n::tr(self.language, "列设置")),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font_px(12.5))
                            .text_color(palette.muted)
                            .child(self.localized("选择显示列、调整列宽与顺序")),
                    ),
            )
            .child(design::secondary_icon_action(
                &palette,
                "settings-columns",
                crate::i18n::tr(self.language, "列设置…"),
                IconName::Columns3,
                palette.text,
                cx.listener(|this, _, _, cx| this.open_columns(cx)),
            ));

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("显示")))
            .child(toggles)
            .child(design::section_label(&palette, self.localized("主题")))
            .child(fields)
            .child(design::section_label(&palette, self.localized("列表")))
            .child(columns)
            .into_any_element()
    }

    fn settings_security(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let motw = self.settings.security.propagate_motw;
        let scan = self.settings.security.amsi_scan;
        let buffer = self.settings.security.scan_buffer_kb;

        let card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-motw",
                    self.localized("解压时传播 Mark-of-the-Web（网络来源标记）"),
                    motw,
                    |settings, value| settings.security.propagate_motw = value,
                    cx,
                ),
                self.localized("传播 Mark-of-the-Web"),
                self.localized("将网络来源标记写入解压后的文件"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-amsi",
                    self.localized("使用 AMSI 扫描解压内容"),
                    scan,
                    |settings, value| settings.security.amsi_scan = value,
                    cx,
                ),
                self.localized("使用 AMSI 扫描解压内容"),
                self.localized("解压后调用 Windows AMSI 检测恶意内容"),
                None,
            ))
            .child(design::field_row(
                &palette,
                true,
                self.localized("扫描缓冲区"),
                chip(format!("{buffer} KB"), &palette).into_any_element(),
            ));

        let note = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(12.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(palette.line)
            .bg(palette.panel)
            .text_size(crate::theme::font_px(12.5))
            .text_color(palette.muted)
            .child(icon(IconName::Lock, palette.accent, 15.0))
            .child(self.localized("密码本使用 Windows DPAPI 加密保存，仅当前用户可解密。"));

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(card)
            .child(note)
            .into_any_element()
    }

    fn settings_advanced(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let recycle = self.settings.advanced.recycle_bin;
        let history = self.settings.advanced.history;
        let long_paths = self.settings.advanced.long_paths;
        let preallocate = self.settings.advanced.preallocate;
        let temp_dir = self.settings.advanced.temp_dir.clone();
        let data_dir = rarkzip_engine::settings::data_dir();
        let temp_label = if temp_dir.trim().is_empty() {
            "%TEMP%\\RarkZip".to_string()
        } else {
            temp_dir
        };

        let toggles = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-recycle",
                    self.localized("删除文件时移入回收站"),
                    recycle,
                    |settings, value| settings.advanced.recycle_bin = value,
                    cx,
                ),
                self.localized("删除文件时移入回收站"),
                self.localized("避免误删后无法恢复"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-history-advanced",
                    self.localized("记住最近打开文件"),
                    history,
                    |settings, value| settings.advanced.history = value,
                    cx,
                ),
                self.localized("记住最近打开文件"),
                self.localized("在开始页下拉菜单中显示最近打开的文件（最多 5 个）"),
                None,
            ))
            .child(design::option_row(
                &palette,
                false,
                self.setting_check_box(
                    "settings-long-paths",
                    self.localized("启用 Windows 长路径"),
                    long_paths,
                    |settings, value| settings.advanced.long_paths = value,
                    cx,
                ),
                self.localized("启用 Windows 长路径"),
                self.localized("支持超过 260 字符的深层目录"),
                Some(design::tag(
                    &palette,
                    self.localized("已默认开启"),
                    design::TagTone::Neutral,
                )),
            ))
            .child(design::option_row(
                &palette,
                true,
                self.setting_check_box(
                    "settings-preallocate",
                    self.localized("解压前预分配磁盘空间"),
                    preallocate,
                    |settings, value| settings.advanced.preallocate = value,
                    cx,
                ),
                self.localized("解压前预分配磁盘空间"),
                self.localized("减少磁盘碎片"),
                None,
            ));

        let paths = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .px(px(20.0))
                    .py(px(14.0))
                    .border_b_1()
                    .border_color(palette.line)
                    .child(
                        div()
                            .text_size(crate::theme::font_px(13.5))
                            .text_color(palette.sub)
                            .child(self.localized("临时文件目录")),
                    )
                    .child(
                        div()
                            .max_w(px(420.0))
                            .truncate()
                            .font_family("Cascadia Mono")
                            .text_size(crate::theme::font_px(12.0))
                            .text_color(palette.muted)
                            .child(temp_label),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .px(px(20.0))
                    .py(px(14.0))
                    .child(
                        div()
                            .text_size(crate::theme::font_px(13.5))
                            .text_color(palette.sub)
                            .child(self.localized("配置与密码本目录")),
                    )
                    .child(
                        div()
                            .max_w(px(420.0))
                            .truncate()
                            .font_family("Cascadia Mono")
                            .text_size(crate::theme::font_px(12.0))
                            .text_color(palette.muted)
                            .child(data_dir.display().to_string()),
                    ),
            );

        let actions = design::setting_card(&palette)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(24.0))
            .px(px(20.0))
            .py(px(12.0))
            .min_h(px(58.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(crate::theme::font_px(13.5))
                            .text_color(palette.text)
                            .child(self.localized("设置文件")),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font_px(12.5))
                            .text_color(palette.muted)
                            .child(self.localized("导出备份或从文件恢复全部设置")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(design::secondary_icon_action(
                        &palette,
                        "settings-export",
                        self.localized("导出设置"),
                        IconName::Upload,
                        palette.text,
                        cx.listener(|this, _, window, cx| {
                            this.export_settings(window, cx);
                        }),
                    ))
                    .child(design::secondary_icon_action(
                        &palette,
                        "settings-import",
                        self.localized("导入设置"),
                        IconName::Download,
                        palette.text,
                        cx.listener(|this, _, window, cx| {
                            this.import_settings(window, cx);
                        }),
                    )),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("行为")))
            .child(toggles)
            .child(design::section_label(&palette, self.localized("目录")))
            .child(paths)
            .child(design::section_label(&palette, self.localized("设置文件")))
            .child(actions)
            .into_any_element()
    }

    fn settings_language(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let current = self.language;
        let tab = |label: &'static str, value: Language, id: &'static str| {
            let selected = current == value;
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .h(px(34.0))
                .px(px(14.0))
                .rounded(px(9.0))
                .border_1()
                .border_color(if selected {
                    palette.accent_soft
                } else {
                    palette.line
                })
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(crate::theme::font_px(13.0))
                .when(selected, |this| {
                    this.bg(palette.accent_soft)
                        .text_color(palette.accent)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!selected, |this| {
                    this.bg(transparent_black())
                        .text_color(palette.text)
                        .hover(|style| style.border_color(palette.accent))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_language(value, window, cx);
                }))
                .child(label)
        };

        let language_card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .child(
                div().flex().flex_wrap().gap(px(6.0)).children(
                    Language::ALL
                        .into_iter()
                        .map(|language| tab(language.label(), language, language.as_setting())),
                ),
            )
            .child(
                div()
                    .text_size(crate::theme::font_px(12.5))
                    .text_color(palette.muted)
                    .child(crate::i18n::tr(
                        current,
                        "切换后立即生效并保存；已内置 20 种语言界面。",
                    )),
            );

        let pack_card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(16.0))
            .child(
                div()
                    .text_size(crate::theme::font_px(12.5))
                    .line_height(relative(1.6))
                    .text_color(palette.muted)
                    .child(crate::i18n::tr(
                        current,
                        "20 种语言包已内置；切换后菜单、设置导航与列表表头同步更新。",
                    )),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(design::section_label(&palette, self.localized("界面语言")))
            .child(language_card)
            .child(design::section_label(&palette, self.localized("语言包")))
            .child(pack_card)
            .into_any_element()
    }

    fn shell_options(&self) -> rarkzip_shell::ShellOptions {
        rarkzip_shell::ShellOptions {
            exe: std::env::current_exe().unwrap_or_default(),
            scope: rarkzip_shell::ShellScope::CurrentUser,
            archive_extensions: self.settings.integration.associations.clone(),
            extract_verbs: self.settings.integration.extract_verbs.clone(),
            extract_any_file: self.settings.integration.extract_any_file,
            hash_menu: self.settings.integration.hash_menu,
            compress_verbs: self.settings.integration.compress_verbs.clone(),
            empty_verbs: self.settings.integration.empty_verbs.clone(),
            double_click: self.settings.integration.double_click.clone(),
            double_click_folder: self.settings.integration.double_click_folder.clone(),
            cascade: self.settings.integration.cascade,
            hide_icon: self.settings.integration.hide_icon,
        }
    }

    /// 菜单设置变更后立即重写注册表（仅在已安装时）。
    fn apply_shell_menu(&mut self, cx: &mut Context<Self>) {
        if self.settings.integration.disable_menu {
            return;
        }
        if !rarkzip_shell::is_installed(rarkzip_shell::ShellScope::CurrentUser) {
            return;
        }
        if let Err(error) = rarkzip_shell::install(&self.shell_options()) {
            self.show_toast(
                crate::i18n::tr_fmt(self.language, "更新右键菜单失败：{}", &[&error]),
                ToastKind::Error,
                cx,
            );
        }
    }

    /// 双击动作变更后，更新已经注册的 ProgID 默认命令。
    fn apply_double_click_action(&mut self, cx: &mut Context<Self>) {
        let exe = std::env::current_exe().unwrap_or_default();
        let action = self.settings.integration.double_click.clone();
        let folder = self.settings.integration.double_click_folder.clone();
        let mut failed = 0usize;
        for (_, extensions) in ASSOCIATION_GROUPS.iter() {
            for extension in extensions.iter() {
                if !rarkzip_shell::is_association_registered(
                    rarkzip_shell::ShellScope::CurrentUser,
                    extension,
                ) {
                    continue;
                }
                if rarkzip_shell::register_association_with_action(
                    rarkzip_shell::ShellScope::CurrentUser,
                    extension,
                    &exe,
                    &action,
                    &folder,
                )
                .is_err()
                {
                    failed += 1;
                }
            }
        }
        if failed > 0 {
            self.show_toast(
                crate::i18n::tr_fmt(
                    self.language,
                    "有 {} 个文件关联的双击动作更新失败",
                    &[&failed],
                ),
                ToastKind::Error,
                cx,
            );
        }
    }

    fn set_hash_setting_algorithms(
        &mut self,
        mut algorithms: Vec<HashAlgorithm>,
        cx: &mut Context<Self>,
    ) {
        algorithms.sort_by_key(|candidate| {
            HashAlgorithm::ALL
                .iter()
                .position(|item| item == candidate)
                .unwrap_or(usize::MAX)
        });
        algorithms.dedup();
        if algorithms.is_empty() {
            return;
        }
        self.hash_batch_algorithms = algorithms.clone();
        self.hash_batch_results.clear();
        self.hash_selected_row = None;
        self.hash_context_menu = None;
        self.settings.hash.algorithms = algorithms
            .iter()
            .map(|item| item.name().to_string())
            .collect();
        self.save_settings();
        cx.notify();
    }

    fn toggle_hash_setting_algorithm(&mut self, algorithm: HashAlgorithm, cx: &mut Context<Self>) {
        let mut algorithms: Vec<HashAlgorithm> = self
            .settings
            .hash
            .algorithms
            .iter()
            .filter_map(|name| HashAlgorithm::from_name(name))
            .collect();
        if let Some(position) = algorithms.iter().position(|item| *item == algorithm) {
            if algorithms.len() <= 1 {
                self.show_toast(
                    tr(self.language, "至少保留一个哈希算法"),
                    ToastKind::Info,
                    cx,
                );
                return;
            }
            algorithms.remove(position);
        } else {
            algorithms.push(algorithm);
        }
        self.set_hash_setting_algorithms(algorithms, cx);
    }

    fn settings_hash(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let language = self.language;
        let selected: Vec<HashAlgorithm> = self
            .settings
            .hash
            .algorithms
            .iter()
            .filter_map(|name| HashAlgorithm::from_name(name))
            .collect();
        let auto_start = self.settings.hash.auto_start;
        let shell_menu = self.settings.integration.hash_menu;
        let uppercase_display = self.settings.hash.uppercase_display;
        let monospace = self.settings.hash.monospace;
        let export_uppercase = self.settings.hash.export_uppercase;
        let export_lf = self.settings.hash.export_lf;
        let export_star = self.settings.hash.export_star;

        let mut algorithm_rows = Vec::new();
        for algorithm in HashAlgorithm::ALL {
            let checked = selected.contains(&algorithm);
            algorithm_rows.push(menu_check_row(
                &palette,
                format!("hash-setting-{}", algorithm.name()),
                checked,
                algorithm.label(),
                cx.listener(move |this, _, _, cx| {
                    this.toggle_hash_setting_algorithm(algorithm, cx);
                }),
            ));
        }
        let algorithms_head = menu_group_head(
            &palette,
            tr(language, "算法"),
            tr(language, "选中的算法将作为“文件哈希”窗口的列显示"),
            vec![
                div()
                    .text_size(crate::theme::font_px(12.0))
                    .text_color(palette.muted)
                    .child(format!(
                        "{} {} / {}",
                        tr(language, "已选"),
                        selected.len(),
                        HashAlgorithm::ALL.len()
                    ))
                    .into_any_element(),
                design::link_action(
                    "hash-setting-all",
                    tr(language, "全选"),
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_hash_setting_algorithms(HashAlgorithm::ALL.to_vec(), cx);
                    }),
                ),
                design::link_action(
                    "hash-setting-default",
                    tr(language, "默认"),
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_hash_setting_algorithms(
                            vec![
                                HashAlgorithm::Sha256,
                                HashAlgorithm::Sha1,
                                HashAlgorithm::Md5,
                                HashAlgorithm::Crc32,
                            ],
                            cx,
                        );
                    }),
                ),
            ],
        );
        let algorithms_card =
            design::setting_card(&palette).child(menu_grid(&palette, algorithm_rows, 4));

        let display_rows = vec![
            menu_check_row(
                &palette,
                "hash-setting-uppercase",
                uppercase_display,
                tr(language, "哈希显示为大写字母"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.uppercase_display = !this.settings.hash.uppercase_display;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "hash-setting-monospace",
                monospace,
                tr(language, "使用等宽字体显示哈希"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.monospace = !this.settings.hash.monospace;
                    this.save_settings();
                    cx.notify();
                }),
            ),
        ];
        let display_head = menu_group_head(
            &palette,
            tr(language, "显示"),
            tr(language, "哈希窗口中的呈现方式"),
            Vec::new(),
        );
        let display_card =
            design::setting_card(&palette).child(menu_grid(&palette, display_rows, 2));

        let export_rows = vec![
            menu_check_row(
                &palette,
                "hash-setting-export-uppercase",
                export_uppercase,
                tr(language, "哈希导出为大写字母"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.export_uppercase = !this.settings.hash.export_uppercase;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "hash-setting-export-lf",
                export_lf,
                tr(language, "使用 Unix 换行符（LF）"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.export_lf = !this.settings.hash.export_lf;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "hash-setting-export-star",
                export_star,
                tr(language, "使用空格加星号（*）分隔"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.export_star = !this.settings.hash.export_star;
                    this.save_settings();
                    cx.notify();
                }),
            ),
        ];
        let export_head = menu_group_head(
            &palette,
            tr(language, "校验和文件"),
            tr(language, "导出格式与文件内容行为"),
            Vec::new(),
        );
        let export_card = design::setting_card(&palette).child(menu_grid(&palette, export_rows, 2));

        let behavior_rows = vec![
            menu_check_row(
                &palette,
                "hash-setting-auto-start",
                auto_start,
                tr(language, "打开文件哈希窗口后自动开始计算"),
                cx.listener(|this, _, _, cx| {
                    this.settings.hash.auto_start = !this.settings.hash.auto_start;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "hash-setting-shell-menu",
                shell_menu,
                tr(language, "在资源管理器中显示“计算文件哈希”"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.hash_menu = !this.settings.integration.hash_menu;
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ),
        ];
        let behavior_head = menu_group_head(
            &palette,
            tr(language, "行为"),
            tr(language, "自动计算与资源管理器集成"),
            Vec::new(),
        );
        let behavior_card =
            design::setting_card(&palette).child(menu_grid(&palette, behavior_rows, 2));

        let note = design::card_note(
            &palette,
            tr(language, "资源管理器菜单对单个或多个文件均有效；选择多个文件时会打开一个哈希窗口并载入全部文件。文件夹不会显示该菜单。"),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(algorithms_head)
            .child(algorithms_card)
            .child(display_head)
            .child(display_card)
            .child(export_head)
            .child(export_card)
            .child(behavior_head)
            .child(behavior_card)
            .child(note)
            .into_any_element()
    }

    fn settings_context_menu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let installed = rarkzip_shell::is_installed(rarkzip_shell::ShellScope::CurrentUser);
        let preview_installed = rarkzip_shell::preview_handler_installed();
        let disabled = self.settings.integration.disable_menu;
        let double_click = self.settings.integration.double_click.clone();
        let custom_folder = self.settings.integration.double_click_folder.clone();
        let extract_keys = self.settings.integration.extract_verbs.clone();
        let extract_any_file = self.settings.integration.extract_any_file;
        let compress_keys = self.settings.integration.compress_verbs.clone();
        let empty_keys = self.settings.integration.empty_verbs.clone();
        let cascade = self.settings.integration.cascade;
        let hide_icon = self.settings.integration.hide_icon;
        let thumbnail_installed = rarkzip_shell::thumbnail_handler_installed();
        let thumbnail_formats = self.settings.integration.thumbnail.formats.clone();
        let thumbnail_prefer_cover = self.settings.integration.thumbnail.prefer_cover;
        let thumbnail_skip_scanlation = self.settings.integration.thumbnail.skip_scanlation;
        let thumbnail_natural_sort = self.settings.integration.thumbnail.natural_sort;

        let status_card = design::setting_card(&palette)
            .flex()
            .items_center()
            .gap(px(14.0))
            .px(px(20.0))
            .py(px(16.0))
            .child(
                div()
                    .w(px(44.0))
                    .h(px(44.0))
                    .flex_none()
                    .rounded(px(11.0))
                    .bg(if installed {
                        palette.ok_soft
                    } else {
                        palette.panel
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(
                        IconName::Menu,
                        if installed { palette.ok } else { palette.muted },
                        21.0,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(crate::theme::font_px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.text)
                            .child(self.localized("资源管理器右键菜单")),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font_px(12.5))
                            .text_color(palette.muted)
                            .child(if disabled {
                                self.localized("右键菜单已禁用；文件关联仍然保留")
                            } else {
                                self.localized("写入 HKCU，无需管理员权限；更改即时生效")
                            }),
                    ),
            )
            .child(design::tag(
                &palette,
                if installed {
                    self.localized("已注册")
                } else {
                    self.localized("未注册")
                },
                if installed {
                    design::TagTone::Ok
                } else {
                    design::TagTone::Neutral
                },
            ))
            .child(if installed {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(design::link_action(
                        "cm-refresh",
                        self.localized("更新菜单"),
                        &palette,
                        cx.listener(|this, _, _, cx| {
                            this.settings.integration.disable_menu = false;
                            this.save_settings();
                            match rarkzip_shell::install(&this.shell_options()) {
                                Ok(()) => this.show_toast(
                                    this.localized("右键菜单已更新为当前版本"),
                                    ToastKind::Success,
                                    cx,
                                ),
                                Err(error) => this.show_toast(
                                    crate::i18n::tr_fmt(this.language, "更新失败：{}", &[&error]),
                                    ToastKind::Error,
                                    cx,
                                ),
                            }
                            cx.notify();
                        }),
                    ))
                    .child(design::secondary_action(
                        &palette,
                        "cm-uninstall",
                        self.localized("卸载"),
                        cx.listener(|this, _, _, cx| {
                            this.settings.integration.disable_menu = true;
                            this.save_settings();
                            match rarkzip_shell::uninstall_context_menu(
                                rarkzip_shell::ShellScope::CurrentUser,
                            ) {
                                Ok(()) => this.show_toast(
                                    this.localized("已移除 RarkZip 右键菜单"),
                                    ToastKind::Success,
                                    cx,
                                ),
                                Err(error) => this.show_toast(
                                    crate::i18n::tr_fmt(this.language, "卸载失败：{}", &[&error]),
                                    ToastKind::Error,
                                    cx,
                                ),
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element()
            } else {
                design::primary_icon_action(
                    "cm-install",
                    self.localized("注册右键菜单"),
                    IconName::ShieldCheck,
                    &palette,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.settings.integration.disable_menu = false;
                        this.save_settings();
                        match rarkzip_shell::install(&this.shell_options()) {
                            Ok(()) => this.show_toast(
                                this.localized("已注册 RarkZip 经典右键菜单"),
                                ToastKind::Success,
                                cx,
                            ),
                            Err(error) => this.show_toast(
                                crate::i18n::tr_fmt(this.language, "注册失败：{}", &[&error]),
                                ToastKind::Error,
                                cx,
                            ),
                        }
                        cx.notify();
                    }),
                )
                .into_any_element()
            });

        let mut double_rows = div().flex().flex_col();
        for (key, title, description) in DOUBLE_CLICK_OPTIONS.iter() {
            let key_owned = key.to_string();
            double_rows = double_rows.child(radio_row(
                &palette,
                format!("cm-double-{key}"),
                double_click == *key,
                self.localized(title),
                self.localized(description),
                cx.listener(move |this, _, _, cx| {
                    this.settings.integration.double_click = key_owned.clone();
                    this.save_settings();
                    this.apply_double_click_action(cx);
                    cx.notify();
                }),
            ));
        }
        let custom_line = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .mx(px(20.0))
            .mb(px(12.0))
            .ml(px(48.0))
            .px(px(14.0))
            .py(px(10.0))
            .rounded(px(9.0))
            .bg(palette.panel)
            .when(double_click != "custom", |this| this.opacity(0.45))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family("Cascadia Mono")
                    .text_size(crate::theme::font_px(12.5))
                    .text_color(if custom_folder.trim().is_empty() {
                        palette.muted
                    } else {
                        palette.text
                    })
                    .child(if custom_folder.trim().is_empty() {
                        self.localized("尚未选择目录").to_string()
                    } else {
                        custom_folder.clone()
                    }),
            )
            .child(design::secondary_action(
                &palette,
                "cm-folder",
                self.localized("浏览…"),
                cx.listener(|this, _, _, cx| {
                    let Some(folder) =
                        crate::components::file_dialog(|| rfd::FileDialog::new().pick_folder())
                    else {
                        return;
                    };
                    this.settings.integration.double_click_folder = folder.display().to_string();
                    this.settings.integration.double_click = "custom".to_string();
                    this.save_settings();
                    this.apply_double_click_action(cx);
                    cx.notify();
                }),
            ));
        let double_card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .child(double_rows)
            .child(custom_line);

        let extract_all: Vec<String> = EXTRACT_MENU_OPTIONS
            .iter()
            .map(|(key, _)| key.to_string())
            .collect();
        let extract_head = menu_group_head(
            &palette,
            self.localized("右键解压菜单"),
            self.localized("勾选后在压缩包的右键菜单中显示"),
            vec![
                design::link_action(
                    "cm-extract-all",
                    self.localized("全选"),
                    &palette,
                    cx.listener(move |this, _, _, cx| {
                        this.settings.integration.extract_verbs = extract_all.clone();
                        this.save_settings();
                        this.apply_shell_menu(cx);
                        cx.notify();
                    }),
                ),
                design::link_action(
                    "cm-extract-none",
                    self.localized("清空"),
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.settings.integration.extract_verbs.clear();
                        this.save_settings();
                        this.apply_shell_menu(cx);
                        cx.notify();
                    }),
                ),
            ],
        );
        let mut extract_rows = Vec::new();
        for (key, title) in EXTRACT_MENU_OPTIONS.iter() {
            let key_owned = key.to_string();
            let checked = extract_keys.iter().any(|item| item.as_str() == *key);
            extract_rows.push(menu_check_row(
                &palette,
                format!("cm-extract-{key}"),
                checked,
                self.localized(title),
                cx.listener(move |this, _, _, cx| {
                    let position = this
                        .settings
                        .integration
                        .extract_verbs
                        .iter()
                        .position(|item| item == &key_owned);
                    if let Some(position) = position {
                        this.settings.integration.extract_verbs.remove(position);
                    } else {
                        this.settings
                            .integration
                            .extract_verbs
                            .push(key_owned.clone());
                    }
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ));
        }
        let preview_row = menu_check_row(
            &palette,
            "cm-extract-preview",
            preview_installed,
            self.localized("预览压缩文件"),
            cx.listener(|this, _, _, cx| {
                if rarkzip_shell::preview_handler_installed() {
                    match rarkzip_shell::unregister_preview_handler() {
                        Ok(()) => this.show_toast(
                            this.localized("已卸载预览处理器"),
                            ToastKind::Success,
                            cx,
                        ),
                        Err(error) => this.show_toast(
                            crate::i18n::tr_fmt(this.language, "卸载失败：{}", &[&error]),
                            ToastKind::Error,
                            cx,
                        ),
                    }
                } else {
                    let dll = std::env::current_exe().ok().and_then(|exe| {
                        exe.parent().map(|parent| parent.join("rarkzip_shell.dll"))
                    });
                    let Some(dll) = dll else {
                        this.show_toast(this.localized("无法定位程序目录"), ToastKind::Error, cx);
                        return;
                    };
                    if !dll.is_file() {
                        this.show_toast(
                            crate::i18n::tr_fmt(
                                this.language,
                                "找不到预览处理器 DLL：{}",
                                &[&dll.display()],
                            ),
                            ToastKind::Error,
                            cx,
                        );
                        return;
                    }
                    match rarkzip_shell::register_preview_handler(&dll) {
                        Ok(()) => this.show_toast(
                            this.localized("已注册 RarkZip 预览处理器"),
                            ToastKind::Success,
                            cx,
                        ),
                        Err(error) => this.show_toast(
                            crate::i18n::tr_fmt(this.language, "注册预览处理器失败：{}", &[&error]),
                            ToastKind::Error,
                            cx,
                        ),
                    }
                }
                cx.notify();
            }),
        );
        let extract_scope_row = menu_check_row(
            &palette,
            "cm-extract-any",
            extract_any_file,
            self.localized("在任意文件类型上显示（含无扩展名）"),
            cx.listener(|this, _, _, cx| {
                this.settings.integration.extract_any_file =
                    !this.settings.integration.extract_any_file;
                this.save_settings();
                this.apply_shell_menu(cx);
                cx.notify();
            }),
        );
        let extract_card = design::setting_card(&palette)
            .child(menu_grid(&palette, vec![extract_scope_row], 1))
            .child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line).flex_none())
            .child(menu_grid(&palette, extract_rows, 2));

        let compress_all: Vec<String> = COMPRESS_MENU_OPTIONS
            .iter()
            .map(|(key, _)| key.to_string())
            .collect();
        let compress_head = menu_group_head(
            &palette,
            self.localized("右键压缩菜单"),
            self.localized("勾选后在文件 / 文件夹的右键菜单中显示"),
            vec![
                design::link_action(
                    "cm-compress-all",
                    self.localized("全选"),
                    &palette,
                    cx.listener(move |this, _, _, cx| {
                        this.settings.integration.compress_verbs = compress_all.clone();
                        this.save_settings();
                        this.apply_shell_menu(cx);
                        cx.notify();
                    }),
                ),
                design::link_action(
                    "cm-compress-none",
                    self.localized("清空"),
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.settings.integration.compress_verbs.clear();
                        this.save_settings();
                        this.apply_shell_menu(cx);
                        cx.notify();
                    }),
                ),
            ],
        );
        let mut compress_rows = Vec::new();
        for (key, title) in COMPRESS_MENU_OPTIONS.iter() {
            let key_owned = key.to_string();
            let checked = compress_keys.iter().any(|item| item.as_str() == *key);
            compress_rows.push(menu_check_row(
                &palette,
                format!("cm-compress-{key}"),
                checked,
                self.localized(title),
                cx.listener(move |this, _, _, cx| {
                    let position = this
                        .settings
                        .integration
                        .compress_verbs
                        .iter()
                        .position(|item| item == &key_owned);
                    if let Some(position) = position {
                        this.settings.integration.compress_verbs.remove(position);
                    } else {
                        this.settings
                            .integration
                            .compress_verbs
                            .push(key_owned.clone());
                    }
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ));
        }
        let compress_card =
            design::setting_card(&palette).child(menu_grid(&palette, compress_rows, 2));

        let empty_head = menu_group_head(
            &palette,
            self.localized("空白处右键菜单"),
            self.localized("在资源管理器空白处单击右键时显示"),
            Vec::new(),
        );
        let mut empty_rows = Vec::new();
        for (key, title) in EMPTY_MENU_OPTIONS.iter() {
            let key_owned = key.to_string();
            let checked = empty_keys.iter().any(|item| item.as_str() == *key);
            empty_rows.push(menu_check_row(
                &palette,
                format!("cm-empty-{key}"),
                checked,
                self.localized(title),
                cx.listener(move |this, _, _, cx| {
                    let position = this
                        .settings
                        .integration
                        .empty_verbs
                        .iter()
                        .position(|item| item == &key_owned);
                    if let Some(position) = position {
                        this.settings.integration.empty_verbs.remove(position);
                    } else {
                        this.settings
                            .integration
                            .empty_verbs
                            .push(key_owned.clone());
                    }
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ));
        }
        let empty_card = design::setting_card(&palette).child(menu_grid(&palette, empty_rows, 1));

        let other_head = menu_group_head(
            &palette,
            self.localized("菜单行为"),
            self.localized("右键菜单的整体行为"),
            Vec::new(),
        );
        let other_rows = vec![
            menu_check_row(
                &palette,
                "cm-disable",
                disabled,
                self.localized("禁用右键菜单"),
                cx.listener(|this, _, _, cx| {
                    let next = !this.settings.integration.disable_menu;
                    this.settings.integration.disable_menu = next;
                    let result = if next {
                        rarkzip_shell::uninstall_context_menu(
                            rarkzip_shell::ShellScope::CurrentUser,
                        )
                    } else {
                        rarkzip_shell::install(&this.shell_options())
                    };
                    this.save_settings();
                    match result {
                        Ok(()) => this.show_toast(
                            if next {
                                this.localized("已禁用 RarkZip 右键菜单")
                            } else {
                                this.localized("已重新注册 RarkZip 右键菜单")
                            },
                            ToastKind::Success,
                            cx,
                        ),
                        Err(error) => this.show_toast(
                            crate::i18n::tr_fmt(this.language, "操作失败：{}", &[&error]),
                            ToastKind::Error,
                            cx,
                        ),
                    }
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "cm-cascade",
                cascade,
                self.localized("层叠右键菜单"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.cascade = !this.settings.integration.cascade;
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "cm-hide-icon",
                hide_icon,
                self.localized("隐藏 RarkZip 图标"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.hide_icon = !this.settings.integration.hide_icon;
                    this.save_settings();
                    this.apply_shell_menu(cx);
                    cx.notify();
                }),
            ),
        ];
        let other_card = design::setting_card(&palette).child(menu_grid(&palette, other_rows, 2));

        let integration_head = menu_group_head(
            &palette,
            self.localized("预览与缩略图"),
            self.localized("在资源管理器中预览压缩包内容，或用封面图片作为缩略图"),
            Vec::new(),
        );
        let thumbnail_master = menu_check_row(
            &palette,
            "cm-thumbnail-enabled",
            thumbnail_installed,
            self.localized("启用压缩包缩略图"),
            cx.listener(|this, _, _, cx| {
                if rarkzip_shell::thumbnail_handler_installed() {
                    match rarkzip_shell::unregister_thumbnail_handler() {
                        Ok(()) => this.show_toast(
                            this.localized("已停用压缩包缩略图"),
                            ToastKind::Success,
                            cx,
                        ),
                        Err(error) => this.show_toast(
                            crate::i18n::tr_fmt(
                                this.language,
                                "停用缩略图处理器失败：{}",
                                &[&error],
                            ),
                            ToastKind::Error,
                            cx,
                        ),
                    }
                } else {
                    if this.settings.integration.thumbnail.formats.is_empty() {
                        this.show_toast(
                            this.localized("请至少选择一种缩略图格式"),
                            ToastKind::Error,
                            cx,
                        );
                        return;
                    }
                    let Some(dll) = shell_dll_path() else {
                        this.show_toast(this.localized("无法定位程序目录"), ToastKind::Error, cx);
                        return;
                    };
                    if !dll.is_file() {
                        this.show_toast(
                            crate::i18n::tr_fmt(
                                this.language,
                                "找不到缩略图处理器 DLL：{}",
                                &[&dll.display()],
                            ),
                            ToastKind::Error,
                            cx,
                        );
                        return;
                    }
                    let formats = this.settings.integration.thumbnail.formats.clone();
                    match rarkzip_shell::register_thumbnail_handler(&dll, &formats) {
                        Ok(()) => this.show_toast(
                            this.localized("已启用压缩包缩略图"),
                            ToastKind::Success,
                            cx,
                        ),
                        Err(error) => this.show_toast(
                            crate::i18n::tr_fmt(
                                this.language,
                                "注册缩略图处理器失败：{}",
                                &[&error],
                            ),
                            ToastKind::Error,
                            cx,
                        ),
                    }
                }
                cx.notify();
            }),
        );

        let mut thumbnail_format_rows = Vec::new();
        for (extension, label) in THUMBNAIL_FORMAT_LABELS.iter() {
            let extension = extension.to_string();
            let checked = thumbnail_formats
                .iter()
                .any(|item| item.eq_ignore_ascii_case(&extension));
            thumbnail_format_rows.push(menu_check_row(
                &palette,
                format!("cm-thumbnail-format-{extension}"),
                checked,
                label,
                cx.listener(move |this, _, _, cx| {
                    let installed = rarkzip_shell::thumbnail_handler_installed();
                    let position = this
                        .settings
                        .integration
                        .thumbnail
                        .formats
                        .iter()
                        .position(|item| item.eq_ignore_ascii_case(&extension));
                    if installed
                        && position.is_some()
                        && this.settings.integration.thumbnail.formats.len() == 1
                    {
                        this.show_toast(
                            this.localized("请至少保留一种缩略图格式"),
                            ToastKind::Error,
                            cx,
                        );
                        return;
                    }
                    if let Some(position) = position {
                        this.settings.integration.thumbnail.formats.remove(position);
                    } else {
                        this.settings
                            .integration
                            .thumbnail
                            .formats
                            .push(extension.clone());
                    }
                    this.save_settings();
                    if installed {
                        let formats = this.settings.integration.thumbnail.formats.clone();
                        if let Some(dll) = shell_dll_path() {
                            if let Err(error) =
                                rarkzip_shell::register_thumbnail_handler(&dll, &formats)
                            {
                                this.show_toast(
                                    crate::i18n::tr_fmt(
                                        this.language,
                                        "更新缩略图设置失败：{}",
                                        &[&error],
                                    ),
                                    ToastKind::Error,
                                    cx,
                                );
                            }
                        }
                    }
                    cx.notify();
                }),
            ));
        }

        let thumbnail_strategy_rows = vec![
            menu_check_row(
                &palette,
                "cm-thumbnail-cover",
                thumbnail_prefer_cover,
                self.localized("优先使用封面图片"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.thumbnail.prefer_cover =
                        !this.settings.integration.thumbnail.prefer_cover;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "cm-thumbnail-skip",
                thumbnail_skip_scanlation,
                self.localized("跳过扫描组 / 宣传图"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.thumbnail.skip_scanlation =
                        !this.settings.integration.thumbnail.skip_scanlation;
                    this.save_settings();
                    cx.notify();
                }),
            ),
            menu_check_row(
                &palette,
                "cm-thumbnail-sort",
                thumbnail_natural_sort,
                self.localized("按自然顺序选择第一张图片"),
                cx.listener(|this, _, _, cx| {
                    this.settings.integration.thumbnail.natural_sort =
                        !this.settings.integration.thumbnail.natural_sort;
                    this.save_settings();
                    cx.notify();
                }),
            ),
        ];

        let integration_card = design::setting_card(&palette)
            .child(menu_grid(&palette, vec![preview_row], 1))
            .child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line).flex_none())
            .child(menu_grid(&palette, vec![thumbnail_master], 1))
            .child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line).flex_none())
            .child(menu_grid(&palette, thumbnail_format_rows, 2))
            .child(div().h(px(1.0)).mx(px(20.0)).bg(palette.line).flex_none())
            .child(menu_grid(&palette, thumbnail_strategy_rows, 2));
        let thumbnail_note = design::card_note(
            &palette,
            self.localized(
                "缩略图由 rarkzip_shell.dll 生成；加密压缩包暂不支持，失败时会显示系统图标。",
            ),
        );

        let preview_note = design::card_note(
            &palette,
            self.localized(
                "预览与缩略图处理器需要 rarkzip_shell.dll 与 rarkzip.exe 放在同一目录。",
            ),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(status_card)
            .child(menu_group_head(
                &palette,
                self.localized("双击动作"),
                self.localized("在资源管理器中双击压缩包时执行的操作"),
                Vec::new(),
            ))
            .child(double_card)
            .child(extract_head)
            .child(extract_card)
            .child(compress_head)
            .child(compress_card)
            .child(empty_head)
            .child(empty_card)
            .child(other_head)
            .child(other_card)
            .child(integration_head)
            .child(integration_card)
            .child(thumbnail_note)
            .child(preview_note)
            .into_any_element()
    }

    fn settings_associations(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let selected = self.settings.integration.associations.clone();

        // 一张卡承载全部格式，用分段头 + 分隔线区分类型；
        // 避免四张卡片叠在一起、每组再各自套一层圆角与边框。
        let mut card = design::setting_card(&palette)
            .flex()
            .flex_col()
            .overflow_hidden();

        for (index, (name, extensions)) in ASSOCIATION_GROUPS.iter().enumerate() {
            let group_count = extensions.len();
            let group_selected = extensions
                .iter()
                .filter(|extension| selected.iter().any(|item| item.as_str() == **extension))
                .count();
            let group_extensions: Vec<String> =
                extensions.iter().map(|ext| ext.to_string()).collect();
            let select_extensions = group_extensions.clone();
            let clear_extensions = group_extensions;

            let mut grid = div()
                .grid()
                .grid_cols(6)
                .gap(px(6.0))
                .px(px(16.0))
                .py(px(12.0));
            for extension in extensions.iter() {
                let is_selected = selected.iter().any(|item| item.as_str() == *extension);
                let taken = matches!(
                    rarkzip_shell::association_status(
                        rarkzip_shell::ShellScope::CurrentUser,
                        extension
                    ),
                    rarkzip_shell::AssociationStatus::Other(_)
                );
                let key = extension.to_string();
                let cell_key = key.clone();
                grid = grid.child(association_cell(
                    &palette,
                    &cell_key,
                    is_selected,
                    taken,
                    cx.listener(move |this, _, _, cx| {
                        let position = this
                            .settings
                            .integration
                            .associations
                            .iter()
                            .position(|item| item == &key);
                        if let Some(position) = position {
                            this.settings.integration.associations.remove(position);
                        } else {
                            this.settings.integration.associations.push(key.clone());
                        }
                        this.save_settings();
                        cx.notify();
                    }),
                ));
            }

            let header = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(36.0))
                .px(px(16.0))
                .bg(palette.panel)
                .child(
                    div()
                        .text_size(crate::theme::font_px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text)
                        .child(self.localized(name)),
                )
                .child(
                    div()
                        .font_family("Cascadia Mono")
                        .text_size(crate::theme::font_px(11.0))
                        .text_color(if group_selected > 0 {
                            palette.accent
                        } else {
                            palette.muted
                        })
                        .child(format!("{}/{}", group_selected, group_count)),
                )
                .child(div().flex_1())
                .child(design::quiet_link_action(
                    format!("assoc-all-{index}"),
                    self.localized("全选"),
                    &palette,
                    cx.listener(move |this, _, _, cx| {
                        for extension in &select_extensions {
                            if !this
                                .settings
                                .integration
                                .associations
                                .iter()
                                .any(|item| item == extension)
                            {
                                this.settings
                                    .integration
                                    .associations
                                    .push(extension.clone());
                            }
                        }
                        this.save_settings();
                        cx.notify();
                    }),
                ))
                .child(design::quiet_link_action(
                    format!("assoc-none-{index}"),
                    self.localized("清空"),
                    &palette,
                    cx.listener(move |this, _, _, cx| {
                        this.settings
                            .integration
                            .associations
                            .retain(|item| !clear_extensions.iter().any(|ext| ext == item));
                        this.save_settings();
                        cx.notify();
                    }),
                ));

            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .when(index > 0, |this| {
                        this.border_t_1().border_color(palette.line)
                    })
                    .child(header)
                    .child(grid),
            );
        }

        div()
            .flex()
            .flex_col()
            .child(card)
            .child(design::card_note(
                &palette,
                self.localized("点「立即应用」后，所选格式的默认打开方式与文件图标一并换成 RarkZip；之后仍可在系统「默认应用」里改回去。"),
            ))
            .into_any_element()
    }

    fn associations_footer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let selected = self.settings.integration.associations.clone();
        let selected_count = ASSOCIATION_GROUPS
            .iter()
            .flat_map(|(_, extensions)| extensions.iter())
            .filter(|extension| selected.iter().any(|item| item.as_str() == **extension))
            .count();
        let total_count: usize = ASSOCIATION_GROUPS
            .iter()
            .map(|(_, extensions)| extensions.len())
            .sum();
        let other_count = ASSOCIATION_GROUPS
            .iter()
            .flat_map(|(_, extensions)| extensions.iter())
            .filter(|extension| {
                matches!(
                    rarkzip_shell::association_status(
                        rarkzip_shell::ShellScope::CurrentUser,
                        extension
                    ),
                    rarkzip_shell::AssociationStatus::Other(_)
                )
            })
            .count();

        let count = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(crate::theme::font_px(12.0))
            .text_color(palette.sub)
            .child(
                div()
                    .font_family("Cascadia Mono")
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.accent)
                    .child(selected_count.to_string()),
            )
            .child(format!(
                "/ {}",
                crate::i18n::tr_fmt(self.language, "{} 种格式已选", &[&total_count])
            ))
            .when(other_count > 0, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .w(px(5.0))
                                .h(px(5.0))
                                .rounded(px(99.0))
                                .bg(Hsla::from(rgb(0xE8A13C))),
                        )
                        .child(crate::i18n::tr_fmt(
                            self.language,
                            "{} 种由其它程序接管",
                            &[&other_count],
                        )),
                )
            });

        let apply = design::primary_icon_action(
            "assoc-apply",
            self.localized("立即应用"),
            IconName::Check,
            &palette,
            false,
            cx.listener(move |this, _, _, cx| {
                let selected = this.settings.integration.associations.clone();
                let action = this.settings.integration.double_click.clone();
                let folder = this.settings.integration.double_click_folder.clone();
                let exe = std::env::current_exe().unwrap_or_default();
                let mut applied = 0usize;
                let mut errors = Vec::new();
                for (_, extensions) in ASSOCIATION_GROUPS.iter() {
                    for extension in extensions.iter() {
                        let result = if selected.iter().any(|item| item.as_str() == *extension) {
                            rarkzip_shell::register_association_with_action(
                                rarkzip_shell::ShellScope::CurrentUser,
                                extension,
                                &exe,
                                &action,
                                &folder,
                            )
                        } else {
                            rarkzip_shell::unregister_association(
                                rarkzip_shell::ShellScope::CurrentUser,
                                extension,
                            )
                        };
                        match result {
                            Ok(()) => applied += 1,
                            Err(error) => errors.push(format!("{extension}: {error}")),
                        }
                    }
                }
                // DefaultIcon 换了文件，Explorer 的图标缓存要重新读一次。
                rarkzip_shell::notify_associations_changed();
                if errors.is_empty() {
                    this.show_toast(
                        crate::i18n::tr_fmt(
                            this.language,
                            "已应用 {} 种格式的文件关联",
                            &[&applied],
                        ),
                        ToastKind::Success,
                        cx,
                    );
                } else {
                    this.show_toast(
                        crate::i18n::tr_fmt(
                            this.language,
                            "部分关联未应用（{} 项）：{}",
                            &[&errors.len(), &errors.first().cloned().unwrap_or_default()],
                        ),
                        ToastKind::Error,
                        cx,
                    );
                }
                cx.notify();
            }),
        );

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .flex_wrap()
            .child(count)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(design::secondary_action(
                        &palette,
                        "assoc-basic",
                        self.localized("基础类型"),
                        cx.listener(|this, _, _, cx| {
                            this.settings.integration.associations = ASSOCIATION_GROUPS
                                .iter()
                                .take(2)
                                .flat_map(|(_, extensions)| extensions.iter())
                                .map(|extension| extension.to_string())
                                .collect();
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(design::secondary_action(
                        &palette,
                        "assoc-all",
                        self.localized("全选"),
                        cx.listener(|this, _, _, cx| {
                            this.settings.integration.associations = all_association_extensions();
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(design::secondary_action(
                        &palette,
                        "assoc-none",
                        self.localized("取消全选"),
                        cx.listener(|this, _, _, cx| {
                            this.settings.integration.associations.clear();
                            this.save_settings();
                            cx.notify();
                        }),
                    ))
                    .child(design::secondary_action(
                        &palette,
                        "assoc-all-users",
                        self.localized("所有用户…"),
                        cx.listener(|this, _, _, cx| {
                            let exe = std::env::current_exe().unwrap_or_default();
                            let spawned = std::process::Command::new(exe)
                                .args(["--elevated", "--apply-associations-all-users"])
                                .spawn()
                                .is_ok();
                            let (message, kind) = if spawned {
                                (
                                    this.localized(
                                        "已请求管理员权限；确认后 zip / 7z / rar 等系统自带格式也会换成 RarkZip 的图标",
                                    ),
                                    ToastKind::Success,
                                )
                            } else {
                                (this.localized("无法启动管理员进程"), ToastKind::Error)
                            };
                            this.show_toast(message, kind, cx);
                            cx.notify();
                        }),
                    ))
                    .child(apply),
            );

        footer.into_any_element()
    }

    fn setting_check_box<F>(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        setter: F,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        F: Fn(&mut Settings, bool) + 'static,
    {
        let palette = self.palette;
        let entity = cx.entity();
        design::switch_box(
            &palette,
            id,
            checked,
            crate::i18n::tr(self.language, label),
            move |_, _, app| {
                entity.update(app, |this, cx| {
                    setter(&mut this.settings, !checked);
                    this.save_settings();
                    cx.notify();
                });
            },
        )
    }

    fn setting_select(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        width: f32,
        kind: DropdownKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let label = label.into();
        let entity = cx.entity();
        let control = div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .h(px(crate::components::CONTROL_HEIGHT))
            .w(px(width))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(13.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(palette.line_strong)
            .bg(palette.bg)
            .cursor_pointer()
            .text_size(crate::theme::font_px(13.5))
            .text_color(palette.text)
            .hover(|style| style.border_color(palette.accent))
            .on_click(cx.listener(move |this, _, _, cx| this.open_dropdown(kind, cx)))
            .on_a11y_action(AccessibleAction::Click, move |_, _, app| {
                entity.update(app, |this, cx| this.open_dropdown(kind, cx));
            })
            .child(div().truncate().child(label))
            .child(icon(IconName::ChevronDown, palette.muted, 14.0))
            .into_any_element();
        self.track_dropdown(kind, control, cx)
    }
}

/// 缩略图格式勾选项；key 必须与 `rarkzip_shell::THUMBNAIL_FORMATS` 一致。
const THUMBNAIL_FORMAT_LABELS: &[(&str, &str)] = &[
    ("zip", "ZIP"),
    ("7z", "7Z"),
    ("rar", "RAR"),
    ("cbz", "CBZ"),
    ("cbr", "CBR"),
];

const DOUBLE_CLICK_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "open",
        "用 RarkZip 打开",
        "在 RarkZip 主窗口中浏览压缩包内容",
    ),
    (
        "smart",
        "智能解压到此",
        "有独立根目录时直接解压，否则自动建同名文件夹",
    ),
    (
        "folder",
        "解压到“压缩文件名”文件夹",
        "在压缩包所在位置创建同名文件夹并解压",
    ),
    ("custom", "智能解压到指定文件夹", "总是解压到下面指定的位置"),
];

// 菜单顺序：解压到此处 → 删除 → 智能解压 → 删除 →
// 独立文件夹 → 删除 → 其他文件夹 → 管理员 → 测试 → 打开 → 预览。
const EXTRACT_MENU_OPTIONS: &[(&str, &str)] = &[
    ("here", "解压到此处(&E)"),
    ("here_delete", "解压到此处并删除"),
    ("smart", "智能解压到此处(&S)"),
    ("smart_delete", "智能解压到此处并删除"),
    ("folder", "解压到独立文件夹"),
    ("folder_delete", "解压到独立文件夹并删除"),
    ("other", "解压到其他文件夹(&B)..."),
    ("admin", "以管理员身份解压"),
    ("test", "测试压缩文件"),
    ("open", "用 RarkZip 打开"),
    ("preview", "压缩文件预览..."),
];

// 菜单顺序：ZIP → 删除 → TAR/TGZ → 7Z → GZ/XZ/ZST →
// 逐项压缩 → 新建压缩包 → 管理员压缩。
const COMPRESS_MENU_OPTIONS: &[(&str, &str)] = &[
    ("zip", "压缩为“文件名.zip”"),
    ("zip_delete", "压缩为“文件名.zip”并删除"),
    ("tar", "压缩为“文件名.tar”"),
    ("tgz", "压缩为“文件名.tgz”"),
    ("sevenz", "压缩为“文件名.7z”"),
    ("gz", "压缩为“文件名.gz”"),
    ("xz", "压缩为“文件名.xz”"),
    ("zst", "压缩为“文件名.zst”"),
    ("each_zip", "压缩为独立的“文件名/文件夹名.zip”"),
    ("each_7z", "压缩为独立的“文件名/文件夹名.7z”"),
    ("gui", "新建压缩包…"),
    ("admin", "以管理员身份压缩"),
];

const EMPTY_MENU_OPTIONS: &[(&str, &str)] =
    &[("open", "在此处打开 RarkZip"), ("new", "在此处新建压缩包")];

fn menu_group_head(
    palette: &Palette,
    title: &'static str,
    hint: &'static str,
    actions: Vec<AnyElement>,
) -> AnyElement {
    // 分组标题与 `section_label` 同一档，直接落在 Mica 上、与卡片左缘对齐。
    // 上下留白交给页面容器的 gap，这里不再自带 margin。
    div()
        .flex()
        .items_baseline()
        .gap(px(10.0))
        .child(
            div()
                .text_size(crate::theme::font_px(14.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(title),
        )
        .child(
            div()
                .text_size(crate::theme::font_px(11.5))
                .text_color(palette.muted)
                .child(hint),
        )
        .child(div().flex_1())
        .children(actions)
        .into_any_element()
}

fn radio_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    selected: bool,
    title: &'static str,
    description: &'static str,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(title)
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_start()
        .gap(px(11.0))
        .px(px(20.0))
        .py(px(11.0))
        .cursor_pointer()
        .hover(|style| style.bg(palette.accent_softer))
        .on_click(onclick)
        .child(
            div()
                .w(px(18.0))
                .h(px(18.0))
                .flex_none()
                .mt(px(1.0))
                .rounded(px(99.0))
                .border(px(if selected { 5.5 } else { 1.5 }))
                .border_color(if selected {
                    palette.accent
                } else {
                    palette.line_strong
                })
                .bg(palette.bg),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(crate::theme::font_px(13.5))
                        .text_color(palette.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(crate::theme::font_px(12.5))
                        .text_color(palette.muted)
                        .child(description),
                ),
        )
        .into_any_element()
}

fn menu_check_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    checked: bool,
    label: &'static str,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label)
        .aria_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .gap(px(10.0))
        .py(px(9.0))
        .cursor_pointer()
        .text_size(crate::theme::font_px(13.5))
        .text_color(palette.sub)
        .hover(|style| style.text_color(palette.accent))
        .on_click(onclick)
        .child(design::check_box_visual(palette, checked, false))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .into_any_element()
}

fn menu_grid(palette: &Palette, rows: Vec<AnyElement>, columns: usize) -> AnyElement {
    if columns <= 1 {
        let mut column = div().w_full().flex().flex_col().px(px(20.0)).py(px(6.0));
        for (index, row) in rows.into_iter().enumerate() {
            column = column.child(
                div()
                    .when(index > 0, |this| {
                        this.border_t_1().border_color(palette.line)
                    })
                    .child(row),
            );
        }
        return column.into_any_element();
    }
    let mut buckets: Vec<Vec<AnyElement>> = (0..columns).map(|_| Vec::new()).collect();
    for (index, row) in rows.into_iter().enumerate() {
        buckets[index % columns].push(
            div()
                .when(index >= columns, |this| this.pt(px(2.0)))
                .child(row)
                .into_any_element(),
        );
    }
    div()
        .w_full()
        .flex()
        .gap(px(24.0))
        .px(px(20.0))
        .py(px(8.0))
        .children(
            buckets
                .into_iter()
                .map(|bucket| div().flex().flex_col().flex_1().min_w_0().children(bucket)),
        )
        .into_any_element()
}

/// 文件关联页展示的受支持格式。仅包含 RarkZip 能识别的归档类型。
const ASSOCIATION_GROUPS: &[(&str, &[&str])] = &[
    (
        "压缩包文件",
        &[
            "zip", "zipx", "rar", "7z", "alz", "egg", "cab", "bh", "001", "arj", "lha", "lzh",
            "pma", "ace", "arc", "aes", "zpaq", "zstd", "br", "pea",
        ],
    ),
    (
        "UNIX 与流压缩",
        &[
            "tar", "gz", "tgz", "bz", "bz2", "tbz", "tbz2", "xz", "txz", "lzma", "tlz", "lz", "uu",
            "uue", "xxe", "z", "lz4", "zst", "tzst",
        ],
    ),
    (
        "软件包",
        &["jar", "war", "apk", "ipa", "xpi", "deb", "asar"],
    ),
    (
        "CD / DVD 镜像",
        &["iso", "img", "isz", "udf", "wim", "bin", "i00"],
    ),
];

fn all_association_extensions() -> Vec<String> {
    ASSOCIATION_GROUPS
        .iter()
        .flat_map(|(_, extensions)| extensions.iter())
        .map(|extension| extension.to_string())
        .collect()
}

/// 单个扩展名的可选单元格。
///
/// 未选中时不着色、不描边，只在悬停时浮出底色；选中时才用强调色描边 +
/// 淡底。79 个格子如果都带边框和胶囊圆角，整页会变成一片“按钮墙”。
/// 强调色色点：26px 色块 + 选中时外面一圈 2px 的文字色圆环。
/// 圆环透明时也保留占位，切换选中不会让整排色点位移。
fn accent_dot(
    palette: &Palette,
    id: impl Into<ElementId>,
    fill: Option<u32>,
    label: &'static str,
    selected: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(30.0))
        .h(px(30.0))
        .flex_none()
        .rounded(px(99.0))
        .border(px(2.0))
        .border_color(if selected {
            palette.text
        } else {
            palette.text.opacity(0.0)
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .when(!selected, |this| {
            this.hover(|style| style.border_color(palette.line_strong))
        })
        .on_click(onclick)
        .child(
            div()
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(99.0))
                .border_1()
                .border_color(palette.line_strong)
                .bg(fill.map(crate::theme::color).unwrap_or(palette.panel))
                .flex()
                .items_center()
                .justify_center()
                .when(fill.is_none(), |this| {
                    this.child(icon(IconName::Plus, palette.muted, 12.0))
                }),
        )
        .into_any_element()
}

fn association_cell(
    palette: &Palette,
    extension: &str,
    selected: bool,
    taken: bool,
    onclick: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(format!("assoc-chip-{extension}"))
        .role(Role::CheckBox)
        .aria_label(extension.to_string())
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .h(px(30.0))
        .px(px(8.0))
        .rounded(px(crate::theme::RADIUS_SM))
        .border_1()
        .border_color(if selected {
            palette.accent_soft
        } else {
            palette.line
        })
        .bg(if selected {
            palette.accent_softer
        } else {
            palette.card
        })
        .flex()
        .items_center()
        .gap(px(7.0))
        .cursor_pointer()
        .font_family("Cascadia Mono")
        .text_size(crate::theme::font_px(12.0))
        .text_color(if selected { palette.text } else { palette.sub })
        .hover(|style| {
            style
                .bg(palette.panel)
                .border_color(palette.line_strong)
                .text_color(palette.text)
        })
        .on_click(onclick)
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .flex_none()
                .rounded(px(3.0))
                .border(px(1.5))
                .border_color(if selected {
                    palette.accent
                } else {
                    palette.line_strong
                })
                .bg(if selected {
                    palette.accent
                } else {
                    palette.card
                })
                .flex()
                .items_center()
                .justify_center()
                .child(if selected {
                    icon(IconName::Check, palette.white, 8.5).into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
        .child(extension.to_string())
        .child(div().flex_1())
        .when(taken, |this| {
            this.child(
                div()
                    .w(px(5.0))
                    .h(px(5.0))
                    .flex_none()
                    .rounded(px(99.0))
                    .bg(palette.warn),
            )
        })
        .into_any_element()
}

fn shell_dll_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join("rarkzip_shell.dll")))
}

fn settings_page_icon(page: SettingsPage) -> IconName {
    match page {
        SettingsPage::General => IconName::House,
        SettingsPage::Associations => IconName::Cable,
        SettingsPage::ContextMenu => IconName::Menu,
        SettingsPage::Extraction => IconName::ArchiveRestore,
        SettingsPage::Compression => IconName::Package,
        SettingsPage::View => IconName::Palette,
        SettingsPage::Security => IconName::ShieldCheck,
        SettingsPage::Advanced => IconName::SlidersHorizontal,
        SettingsPage::Language => IconName::Globe,
        SettingsPage::Hash => IconName::Hash,
    }
}

fn settings_page_subtitle(page: SettingsPage, language: Language) -> &'static str {
    tr(
        language,
        match page {
            SettingsPage::General => "启动与列表行为，所有更改即时生效",
            SettingsPage::Associations => {
                "决定双击压缩包时由 RarkZip 处理哪些格式；应用后这些格式的图标也按类型区分"
            }
            SettingsPage::ContextMenu => {
                "管理 Windows 资源管理器中的右键菜单、预览与缩略图集成，更改即时生效"
            }
            SettingsPage::Extraction => "控制解压行为与资源占用，所有更改即时生效",
            SettingsPage::Compression => "默认格式、压缩级别与排除规则",
            SettingsPage::View => "界面外观、布局与列表显示",
            SettingsPage::Security => "解压安全策略与恶意内容扫描",
            SettingsPage::Advanced => "临时目录、回收站与配置导入导出",
            SettingsPage::Language => "界面语言与语言包",
            SettingsPage::Hash => "配置“计算文件哈希”的默认算法、显示方式与校验和导出",
        },
    )
}

fn memory_label(mb: u32) -> String {
    if mb >= 1024 && mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else {
        format!("{} MB", mb)
    }
}
