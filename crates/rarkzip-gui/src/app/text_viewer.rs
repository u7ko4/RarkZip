//! 归档内文本文件的独立查看窗口。
//!
//! 双击文本条目时打开：优先读取预览已经抽取好的缓存，否则只抽取当前条目到
//! 临时目录再读入内存。窗口本身不提供编辑能力，只负责行号、语法高亮、
//! 查找与复制。

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;
use rarkzip_engine::format_size;

use crate::components::IconName;
use crate::i18n::{tr, tr_fmt, Language};
use crate::theme::{self, Palette};

use super::TextPreview;

/// 打开查看器所需的归档与条目信息。
#[derive(Debug, Clone)]
pub(crate) struct TextViewerRequest {
    pub archive: PathBuf,
    pub archive_name: String,
    pub entry: String,
    pub index: usize,
    pub size: u64,
    pub password: Option<String>,
    /// 预览面板已经抽取好的缓存文件；存在时无需再次解压。
    pub cached: Option<PathBuf>,
    pub language: Language,
    pub palette: Palette,
    pub dark: bool,
    pub custom_titlebar: bool,
}

enum ViewerState {
    Loading,
    Ready { text: TextPreview },
    Error(String),
}

pub(crate) struct TextViewer {
    palette: Palette,
    language: Language,
    title: SharedString,
    archive_name: SharedString,
    size: u64,
    custom_titlebar: bool,
    focus_handle: FocusHandle,
    editor: Entity<EditorState>,
    state: ViewerState,
    copied: bool,
}

impl TextViewer {
    pub(crate) fn open(
        cx: &mut App,
        request: TextViewerRequest,
    ) -> Result<WindowHandle<Self>, String> {
        let title = entry_name(&request.entry).to_string();
        let bounds = WindowBounds::centered(size(px(920.0), px(680.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            window_background: theme::window_background(),
            titlebar: Some(TitlebarOptions {
                title: Some(title.clone().into()),
                appears_transparent: request.custom_titlebar,
                traffic_light_position: None,
            }),
            window_min_size: Some(size(px(520.0), px(360.0))),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            crate::material::setup(crate::material::hwnd_of(window), request.dark, false);
            cx.new(|cx| Self::new(window, cx, request))
        })
        .map_err(|error| error.to_string())
    }

    fn new(window: &mut Window, cx: &mut Context<Self>, request: TextViewerRequest) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(editor_language(&request.entry))
                .indent_guides(false)
        });
        let mut view = Self {
            palette: request.palette,
            language: request.language,
            title: entry_name(&request.entry).into(),
            archive_name: request.archive_name.clone().into(),
            size: request.size,
            custom_titlebar: request.custom_titlebar,
            focus_handle: cx.focus_handle(),
            editor,
            state: ViewerState::Loading,
            copied: false,
        };

        if let Some(path) = request.cached.as_ref().filter(|path| path.exists()) {
            match super::read_text_file(path, super::TEXT_VIEWER_LIMITS, request.language, false) {
                Ok(text) => view.apply_text(text, window, cx),
                Err(error) => view.state = ViewerState::Error(error),
            }
        } else {
            view.spawn_load(request, window, cx);
        }
        if matches!(view.state, ViewerState::Loading) {
            window.focus(&view.focus_handle, cx);
        }
        view
    }

    fn spawn_load(&mut self, request: TextViewerRequest, window: &Window, cx: &mut Context<Self>) {
        let target = super::preview_cache_path(&request.archive, request.index, &request.entry);
        let archive = request.archive;
        let password = request.password;
        let entry = request.entry;
        let index = request.index;
        let language = request.language;
        cx.spawn_in(window, async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    super::extract_entry(&archive, password.as_deref(), index, &entry, &target)
                        .and_then(|path| {
                            super::read_text_file(&path, super::TEXT_VIEWER_LIMITS, language, false)
                        })
                })
                .await;
            let _ = weak.update_in(cx, |view, window, cx| match result {
                Ok(text) => view.apply_text(text, window, cx),
                Err(error) => {
                    view.state = ViewerState::Error(error);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn apply_text(&mut self, text: TextPreview, window: &mut Window, cx: &mut Context<Self>) {
        let content = text.content.clone();
        let focus = self.editor.read(cx).focus_handle(cx).clone();
        self.editor
            .update(cx, |state, cx| state.set_value(content, window, cx));
        self.state = ViewerState::Ready { text };
        window.focus(&focus, cx);
        cx.notify();
    }

    fn copy_all(&mut self, cx: &mut Context<Self>) {
        let ViewerState::Ready { text } = &self.state else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.content.to_string()));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1400))
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.copied {
                    this.copied = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn render_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let ready = matches!(self.state, ViewerState::Ready { .. });
        let copied = self.copied;
        let copy_color = if copied { palette.accent } else { palette.text };
        let copy_button = div()
            .id("text-viewer-copy")
            .debug_selector(|| "text-viewer-copy".to_string())
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .text_size(crate::theme::font_px(11.5))
            .text_color(copy_color)
            .when(ready, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(palette.hover_strong))
            })
            .when(copied, |this| this.bg(palette.accent_soft))
            .when(!ready, |this| this.opacity(0.4))
            .on_click(cx.listener(|this, _, _, cx| this.copy_all(cx)))
            .child(crate::components::icon(
                if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                },
                copy_color,
                14.0,
            ))
            .child(tr(
                self.language,
                if copied { "已复制" } else { "复制全文" },
            ));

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
                    "text-viewer-min",
                    IconName::Minus,
                    WindowControlArea::Min,
                    false,
                ))
                .child(self.window_control(
                    "text-viewer-max",
                    max_icon,
                    WindowControlArea::Max,
                    false,
                ))
                .child(self.window_control(
                    "text-viewer-close",
                    IconName::X,
                    WindowControlArea::Close,
                    true,
                ))
                .into_any_element()
        });

        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(crate::theme::TITLEBAR_HEIGHT))
            .pl(px(12.0))
            .pr(px(if self.custom_titlebar { 8.0 } else { 12.0 }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(self.custom_titlebar, |this| {
                        this.window_control_area(WindowControlArea::Drag)
                    })
                    .child(crate::components::icon(
                        IconName::FileText,
                        palette.accent,
                        crate::theme::TITLEBAR_ICON_SIZE,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font_px(
                                        crate::theme::TITLEBAR_FONT_SIZE,
                                    ))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.text)
                                    .child(self.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font_px(10.5))
                                    .text_color(palette.muted)
                                    .child(self.archive_name.clone()),
                            ),
                    ),
            )
            .child(copy_button)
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
            .text_color(palette.sub)
            .when(danger, |this| {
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

    fn render_body(&self) -> AnyElement {
        match &self.state {
            ViewerState::Loading => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .child(crate::components::icon(
                    IconName::FileText,
                    self.palette.sub,
                    28.0,
                ))
                .child(
                    div()
                        .text_size(crate::theme::body())
                        .text_color(self.palette.sub)
                        .child(tr(self.language, "正在读取文本…")),
                )
                .into_any_element(),
            ViewerState::Error(error) => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .px(px(40.0))
                .child(crate::components::icon(
                    IconName::CircleX,
                    self.palette.warn,
                    28.0,
                ))
                .child(
                    div()
                        .text_size(crate::theme::body())
                        .text_color(self.palette.sub)
                        .text_center()
                        .child(error.clone()),
                )
                .into_any_element(),
            ViewerState::Ready { .. } => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .debug_selector(|| "text-viewer-editor".to_string())
                .child(
                    Editor::new(&self.editor)
                        .readonly(true)
                        .appearance(false)
                        .bordered(false)
                        .text_size(crate::theme::font_px(12.5))
                        .size_full(),
                )
                .into_any_element(),
        }
    }

    fn render_status(&self) -> AnyElement {
        let palette = self.palette;
        let meta = match &self.state {
            ViewerState::Ready { text } => {
                let mut meta = format!(
                    "{} · {} · {}",
                    text.encoding,
                    tr_fmt(self.language, "{} 行", &[&text.lines]),
                    format_size(self.size)
                );
                if text.truncated {
                    meta.push_str(" · ");
                    meta.push_str(tr(self.language, "仅显示前部分内容"));
                }
                meta
            }
            ViewerState::Loading => tr(self.language, "正在读取文本…").to_string(),
            ViewerState::Error(error) => error.clone(),
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .flex_none()
            .h(px(30.0))
            .px(px(12.0))
            .border_t_1()
            .border_color(palette.line)
            .text_size(crate::theme::font_px(11.5))
            .text_color(palette.sub)
            .child(div().min_w_0().truncate().child(meta))
            .child(
                div()
                    .max_w(px(360.0))
                    .truncate()
                    .text_color(palette.muted)
                    .child(self.archive_name.clone()),
            )
            .into_any_element()
    }
}

impl Render for TextViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title(&self.title);
        let titlebar = self.render_titlebar(window, cx);
        let body = self.render_body();
        let status = self.render_status();
        let palette = self.palette;
        div()
            .id("text-viewer-root")
            .debug_selector(|| "text-viewer-root".to_string())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key.eq_ignore_ascii_case("escape") {
                    this.close_window(window, cx);
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.frame)
            .text_color(palette.text)
            .font_family(theme::ui_font_family())
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .mx(px(4.0))
                    .mb(px(4.0))
                    .rounded(px(theme::RADIUS_MD))
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.paper)
                    .overflow_hidden()
                    .child(body)
                    .child(status),
            )
    }
}

impl TextViewer {
    fn close_window(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        window.remove_window();
    }
}

fn entry_name(entry: &str) -> &str {
    entry.rsplit('/').next().unwrap_or(entry)
}

/// 根据文件名挑选 syntect 语法 token；未识别时按纯文本显示。
fn editor_language(entry: &str) -> &'static str {
    let file_name = Path::new(entry)
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if file_name == "makefile" {
        return "make";
    }
    if file_name == "dockerfile" {
        return "dockerfile";
    }
    match Path::new(&file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
    {
        "md" | "markdown" | "mdx" => "markdown",
        "json" | "jsonl" | "jsonc" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "ini" | "cfg" | "conf" | "config" | "properties" | "env" => "ini",
        "csv" | "tsv" => "csv",
        "html" | "htm" | "xhtml" | "vue" | "svelte" => "html",
        "xml" | "xsl" | "xslt" | "svg" => "xml",
        "css" | "scss" | "sass" | "less" => "css",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "tsx" => "typescript",
        "rs" => "rust",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "csharp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "go" => "go",
        "py" | "pyw" => "python",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "m" | "mm" => "objective-c",
        "lua" => "lua",
        "pl" | "pm" => "perl",
        "sh" | "bash" | "zsh" | "fish" => "bash",
        "bat" | "cmd" => "bat",
        "ps1" | "psm1" => "powershell",
        "sql" => "sql",
        "r" => "r",
        "dart" => "dart",
        "scala" => "scala",
        "clj" | "cljs" => "clojure",
        "ex" | "exs" => "elixir",
        "erl" | "hrl" => "erlang",
        "hs" => "haskell",
        "nim" => "nim",
        "zig" => "zig",
        "v" => "verilog",
        "asm" | "s" => "asm",
        "diff" | "patch" => "diff",
        "tex" => "latex",
        "bib" => "bibtex",
        "gradle" => "groovy",
        _ => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::editor_language;

    #[test]
    fn maps_common_extensions_to_syntax_tokens() {
        assert_eq!(editor_language("src/main.rs"), "rust");
        assert_eq!(editor_language("README.md"), "markdown");
        assert_eq!(editor_language("package.json"), "json");
        assert_eq!(editor_language("ci.yml"), "yaml");
        assert_eq!(editor_language("Cargo.toml"), "toml");
        assert_eq!(editor_language("index.tsx"), "typescript");
        assert_eq!(editor_language("Makefile"), "make");
        assert_eq!(editor_language("notes.unknown"), "text");
    }
}

#[cfg(test)]
mod ui_tests {
    use std::path::PathBuf;

    use gpui_kit::{AppContext, TestAppContext, VisualTestContext};

    use super::{TextViewer, TextViewerRequest, ViewerState};
    use crate::i18n::Language;
    use crate::theme::{Palette, Skin};

    fn pump(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn cached_text_renders_in_readonly_editor(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("readme.md");
        std::fs::write(&path, "# RarkZip\n\nfn main() {}\n").unwrap();

        let request = TextViewerRequest {
            archive: PathBuf::from("demo.zip"),
            archive_name: "demo.zip".to_string(),
            entry: "docs/readme.md".to_string(),
            index: 0,
            size: 28,
            password: None,
            cached: Some(path),
            language: Language::Zh,
            palette: Palette::for_skin(false, Skin::Blue),
            dark: false,
            custom_titlebar: false,
        };
        let (view, visual) = cx.add_window_view(|window, cx| TextViewer::new(window, cx, request));
        pump(visual);

        assert!(
            visual.debug_bounds("text-viewer-root").is_some(),
            "查看器窗口未渲染"
        );
        assert!(
            visual.debug_bounds("text-viewer-editor").is_some(),
            "只读编辑器未渲染"
        );
        assert!(
            visual.debug_bounds("text-viewer-copy").is_some(),
            "复制全文按钮未渲染"
        );
        visual.update_entity(&view, |view, cx| {
            let ViewerState::Ready { text } = &view.state else {
                panic!("查看器没有进入就绪状态");
            };
            assert_eq!(text.encoding, "UTF-8");
            assert_eq!(text.lines, 3);
            assert!(view.editor.read(cx).value().contains("fn main"));
            view.copy_all(cx);
            assert!(view.copied);
        });
        assert_eq!(
            visual
                .read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("# RarkZip\n\nfn main() {}\n")
        );
    }
}
