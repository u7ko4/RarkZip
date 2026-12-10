use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crossbeam_channel::{unbounded, Receiver, Sender};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{
    v_virtual_list, InteractiveElementExt, Sizable, VirtualListScrollHandle,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

use rarkzip_engine::{
    checksum_expectations, format_size, hash_file_many, hash_file_with_progress, open_archive,
    parse_checksum_text, ArchiveFormat, ArchiveInfo, Codepage, CreateOutcome, EngineError,
    ExtractMode, ExtractOptions, HashAlgorithm, OpenOptions, PasswordBook, RecoveryControl,
    RecoveryMode, RecoveryOptions, RecoveryOutcome, Settings, ZipAlgorithm,
};

use crate::components::*;
use crate::design;
use crate::i18n::{tr, Language};
use crate::task::*;
use crate::theme::{self, Palette, Skin, ThemeMode};

mod chrome;
mod context_menu;
mod crypt_view;
mod dropdown;
mod main_view;
mod menu;
mod settings_view;
mod signature_view;
mod text_viewer;

pub(crate) use dropdown::DropdownKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Tasks,
    Settings,
    NewArchive,
    PasswordManager,
    PasswordRecovery,
    Hash,
    Crypt,
    Signature,
}

impl Page {
    /// 顶栏二级页面模式显示的页面名。
    fn title(self, language: Language) -> &'static str {
        match self {
            Self::Main => crate::i18n::tr(language, "RarkZip"),
            Self::Tasks => crate::i18n::tr(language, "任务中心"),
            Self::Settings => crate::i18n::tr(language, "设置"),
            Self::NewArchive => crate::i18n::tr(language, "新建压缩文件"),
            Self::PasswordManager => crate::i18n::tr(language, "密码管理器"),
            Self::PasswordRecovery => crate::i18n::tr(language, "密码恢复"),
            Self::Hash => crate::i18n::tr(language, "文件哈希"),
            Self::Crypt => crate::i18n::tr(language, "文件与文本加密"),
            Self::Signature => crate::i18n::tr(language, "GnuPG 签名工具"),
        }
    }
}

/// 应用主菜单中的二级子菜单。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuSubmenu {
    Tools,
    Recent,
}

/// 以独立系统窗口打开的功能页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeatureWindow {
    NewArchive,
    PasswordRecovery,
    Hash,
    Crypt,
    Signature,
}

impl FeatureWindow {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::NewArchive => "新建压缩文件",
            Self::PasswordRecovery => "密码恢复",
            Self::Hash => "文件哈希",
            Self::Crypt => "文件与文本加密",
            Self::Signature => "GnuPG 签名工具",
        }
    }

    pub(crate) fn title_for(self, language: Language) -> &'static str {
        match self {
            Self::NewArchive => crate::i18n::tr(language, "新建压缩文件"),
            Self::PasswordRecovery => crate::i18n::tr(language, "密码恢复"),
            Self::Hash => crate::i18n::tr(language, "文件哈希"),
            Self::Crypt => crate::i18n::tr(language, "文件与文本加密"),
            Self::Signature => crate::i18n::tr(language, "GnuPG 签名工具"),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::NewArchive => IconName::FileText,
            Self::PasswordRecovery => IconName::Key,
            Self::Hash => IconName::Hash,
            Self::Crypt => IconName::LockKeyhole,
            Self::Signature => IconName::Signature,
        }
    }

    fn page(self) -> Page {
        match self {
            Self::NewArchive => Page::NewArchive,
            Self::PasswordRecovery => Page::PasswordRecovery,
            Self::Hash => Page::Hash,
            Self::Crypt => Page::Crypt,
            Self::Signature => Page::Signature,
        }
    }

    pub(crate) fn size(self) -> (f32, f32) {
        match self {
            Self::NewArchive => (980.0, 580.0),
            Self::PasswordRecovery => (720.0, 620.0),
            Self::Hash => (1040.0, 640.0),
            Self::Crypt => (1120.0, 760.0),
            Self::Signature => (1040.0, 780.0),
        }
    }

    /// 恢复上次尺寸时的下限：页面里的工具栏/页脚在更窄的窗口里会互相挤压。
    pub(crate) fn min_size(self) -> (f32, f32) {
        match self {
            Self::NewArchive => (900.0, 600.0),
            Self::PasswordRecovery => (620.0, 560.0),
            Self::Hash => (860.0, 560.0),
            Self::Crypt => (900.0, 600.0),
            Self::Signature => (900.0, 620.0),
        }
    }

    /// 尺寸记忆使用的稳定键。
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::NewArchive => "new_archive",
            Self::PasswordRecovery => "recovery",
            Self::Hash => "hash",
            Self::Crypt => "crypt",
            Self::Signature => "signature",
        }
    }
}

/// 独立新建压缩包窗口的结果状态。
#[derive(Debug, Clone)]
pub(crate) enum FeatureOutcome {
    Created(PathBuf),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsPage {
    General,
    Associations,
    ContextMenu,
    Extraction,
    Compression,
    View,
    Security,
    Advanced,
    Language,
    Hash,
}

impl SettingsPage {
    const ALL: [SettingsPage; 10] = [
        SettingsPage::General,
        SettingsPage::Associations,
        SettingsPage::ContextMenu,
        SettingsPage::Extraction,
        SettingsPage::Compression,
        SettingsPage::View,
        SettingsPage::Security,
        SettingsPage::Advanced,
        SettingsPage::Language,
        SettingsPage::Hash,
    ];

    /// 设置侧边栏的展示顺序；与持久化索引使用的 `ALL` 解耦，避免调整顺序后错页。
    const NAV_ORDER: [SettingsPage; 10] = [
        SettingsPage::General,
        SettingsPage::Associations,
        SettingsPage::ContextMenu,
        SettingsPage::Extraction,
        SettingsPage::Compression,
        SettingsPage::Hash,
        SettingsPage::View,
        SettingsPage::Security,
        SettingsPage::Advanced,
        SettingsPage::Language,
    ];

    fn label(self, language: Language) -> &'static str {
        tr(
            language,
            match self {
                Self::General => "常规",
                Self::Associations => "文件关联",
                Self::ContextMenu => "系统集成",
                Self::Extraction => "解压",
                Self::Compression => "压缩",
                Self::View => "外观",
                Self::Security => "安全",
                Self::Advanced => "高级",
                Self::Language => "语言",
                Self::Hash => "哈希",
            },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SortColumn {
    Name,
    Compressed,
    Original,
    Type,
    Modified,
    Method,
    Encryption,
    Crc,
    Attributes,
    Comment,
    Extra,
}

impl SortColumn {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Original => "original",
            Self::Compressed => "compressed",
            Self::Type => "kind",
            Self::Modified => "modified",
            Self::Method => "method",
            Self::Encryption => "encryption",
            Self::Crc => "crc",
            Self::Attributes => "attributes",
            Self::Comment => "comment",
            Self::Extra => "extra",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "name" => Self::Name,
            "original" => Self::Original,
            "compressed" => Self::Compressed,
            "kind" | "type" => Self::Type,
            "modified" => Self::Modified,
            "method" => Self::Method,
            "encryption" => Self::Encryption,
            "crc" => Self::Crc,
            "attributes" => Self::Attributes,
            "comment" => Self::Comment,
            "extra" => Self::Extra,
            _ => return None,
        })
    }

    fn label(self) -> &'static str {
        match self {
            Self::Name => "名称",
            Self::Compressed => "压缩后",
            Self::Original => "大小",
            Self::Type => "类型",
            Self::Modified => "修改时间",
            Self::Method => "方法",
            Self::Encryption => "加密",
            Self::Crc => "CRC",
            Self::Attributes => "属性",
            Self::Comment => "注释",
            Self::Extra => "扩展",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileViewMode {
    List,
    Icons,
}

impl FileViewMode {
    fn from_setting(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "icons" | "grid" | "thumbnails" => Self::Icons,
            _ => Self::List,
        }
    }

    fn as_setting(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Icons => "icons",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContextTarget {
    Row(usize),
    Blank,
}

#[derive(Debug, Clone, Copy)]
struct ArchiveContextMenu {
    x: f32,
    y: f32,
    target: ContextTarget,
}

#[derive(Debug, Clone)]
enum Row {
    Entry(usize),
}

#[derive(Default, Clone)]
struct DirNode {
    path: String,
    children: BTreeMap<String, DirNode>,
    direct_files: usize,
    total_files: usize,
}

impl DirNode {
    fn count_files(&mut self) -> usize {
        self.total_files = self.direct_files
            + self
                .children
                .values_mut()
                .map(|child| child.count_files())
                .sum::<usize>();
        self.total_files
    }
}

struct ArchiveState {
    path: PathBuf,
    info: ArchiveInfo,
    password: Option<String>,
    tree: DirNode,
}

#[derive(Default)]
struct PreviewState {
    entry: Option<usize>,
    image_path: Option<PathBuf>,
    text: Option<TextPreview>,
    dimensions: Option<(u32, u32)>,
    error: Option<String>,
    cache: HashMap<usize, PathBuf>,
    generation: u64,
}

/// 文本预览：正文、编码、行数，以及是否因体积/行数上限被截断。
#[derive(Debug)]
struct TextPreview {
    content: SharedString,
    encoding: &'static str,
    lines: usize,
    truncated: bool,
}

/// `refresh_preview` 的后台结果：图片给路径和尺寸，文本给已解码的正文。
#[derive(Debug)]
enum PreviewContent {
    Image {
        path: PathBuf,
        dimensions: Option<(u32, u32)>,
    },
    Text(TextPreview),
}

#[derive(Debug, Clone)]
enum PendingAction {
    Open {
        path: PathBuf,
    },
    Extract {
        path: PathBuf,
        options: ExtractOptions,
    },
    Verify {
        path: PathBuf,
    },
    OpenEntry {
        archive: PathBuf,
        index: usize,
        entry: String,
    },
    /// 在独立文本查看器中打开归档内的文本条目。
    OpenTextViewer {
        archive: PathBuf,
        index: usize,
        entry: String,
    },
    /// 正在运行的任务请求密码：把输入送回阻塞中的工作线程。
    Prompt {
        task_id: u64,
        responder: Sender<Option<String>>,
    },
}

#[derive(Debug, Clone)]
// 弹窗由 UI 事件逐个创建，体积差异不影响热路径，避免为少量枚举值引入 Box。
#[allow(clippy::large_enum_variant)]
enum Modal {
    Password {
        archive: PathBuf,
        pending: PendingAction,
        error: Option<String>,
        /// 嵌套层等场景下由引擎给出的提示文本。
        message: Option<String>,
    },
    Rename {
        index: usize,
    },
    NewFolder {
        parent: String,
    },
    Comment,
    Columns,
    Toolbar,
    ConfirmDeletePassword {
        index: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoveryUiMode {
    Dictionary,
    Mask,
    Brute,
}

#[derive(Debug, Clone)]
struct HashBatchItem {
    path: PathBuf,
    hashes: Vec<(HashAlgorithm, String)>,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HashExportFormat {
    Sha256Sum,
    Md5Sum,
    Sfv,
}

impl HashExportFormat {
    const ALL: [Self; 3] = [Self::Sha256Sum, Self::Md5Sum, Self::Sfv];

    fn label(self) -> &'static str {
        match self {
            Self::Sha256Sum => "SHA256SUM",
            Self::Md5Sum => "MD5SUM",
            Self::Sfv => "SFV",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Sha256Sum => "sha256",
            Self::Md5Sum => "md5",
            Self::Sfv => "sfv",
        }
    }
}

#[derive(Debug, Clone)]
struct HashContextMenu {
    x: f32,
    y: f32,
    file: PathBuf,
    algorithm: Option<HashAlgorithm>,
    hash: Option<String>,
}

fn hash_algorithms_from_settings(settings: &Settings) -> Vec<HashAlgorithm> {
    let mut algorithms: Vec<HashAlgorithm> = settings
        .hash
        .algorithms
        .iter()
        .filter_map(|name| HashAlgorithm::from_name(name))
        .collect();
    algorithms.sort_by_key(|algorithm| {
        HashAlgorithm::ALL
            .iter()
            .position(|candidate| candidate == algorithm)
            .unwrap_or(usize::MAX)
    });
    algorithms.dedup();
    if algorithms.is_empty() {
        vec![
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha1,
            HashAlgorithm::Md5,
            HashAlgorithm::Crc32,
        ]
    } else {
        algorithms
    }
}

fn hash_expectations_from_text(text: &str) -> HashMap<String, String> {
    let entries = parse_checksum_text(text);
    if !entries.is_empty() {
        return checksum_expectations(&entries);
    }
    let compact: String = text
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != ':' && *ch != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    let valid_length = matches!(compact.len(), 8 | 16 | 32 | 40 | 64 | 128);
    if valid_length && compact.chars().all(|ch| ch.is_ascii_hexdigit()) {
        HashMap::from([("*".to_string(), compact)])
    } else {
        HashMap::new()
    }
}

#[derive(Debug)]
enum HashBatchEvent {
    Progress {
        run_id: u64,
        done: usize,
        total: usize,
    },
    Done {
        run_id: u64,
        results: Vec<HashBatchItem>,
    },
}

#[derive(Debug)]
enum RecoveryEvent {
    Progress {
        run_id: u64,
        attempts: u64,
        total: u64,
    },
    Done {
        run_id: u64,
        result: std::result::Result<RecoveryOutcome, String>,
    },
}

struct NewArchiveDraft {
    sources: Vec<PathBuf>,
    source_bytes: u64,
    format: ArchiveFormat,
    level: u8,
    include_root: bool,
    test_after: bool,
    delete_sources: bool,
    output_dir: Option<PathBuf>,
    zip_algorithm: ZipAlgorithm,
    sfx: bool,
    /// 分卷大小（MB）；0 表示不分卷。
    volume_size_mb: u32,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Info,
    Success,
    Error,
}

struct Toast {
    message: String,
    kind: ToastKind,
    serial: u64,
}

pub struct MainView {
    focus_handle: FocusHandle,
    palette: Palette,
    theme_mode: ThemeMode,
    skin: Skin,
    settings: Settings,
    language: Language,
    page: Page,
    menu_open: bool,
    menu_submenu: Option<MenuSubmenu>,
    /// 悬停计时令牌：离开或切换菜单项时递增，使旧的 1 秒延时失效。
    menu_hover_serial: u64,
    dropdown: Option<DropdownKind>,
    dropdown_bounds: HashMap<DropdownKind, Bounds<Pixels>>,
    settings_page: SettingsPage,
    archive: Option<ArchiveState>,
    selected: Option<usize>,
    multi_selected: HashSet<usize>,
    archive_menu: Option<ArchiveContextMenu>,
    file_view: FileViewMode,
    current_dir: String,
    expanded: HashSet<String>,
    sort_column: SortColumn,
    sort_direction: SortDirection,
    search: Entity<InputState>,
    search_query: String,
    rows: Vec<Row>,
    row_sizes: Rc<Vec<Size<Pixels>>>,
    list_scroll: VirtualListScrollHandle,
    table_scroll: ScrollHandle,
    hash_table_scroll: ScrollHandle,
    /// 左侧目录树与右侧预览面板各自的滚动句柄：只用于挂载滚动条，
    /// 滚动本身仍由 `overflow_y_scroll` 处理。
    tree_scroll: ScrollHandle,
    preview_scroll: ScrollHandle,
    table_scroll_bounds: Option<Bounds<Pixels>>,
    h_scroll_drag: Option<f32>,
    tasks: Vec<TaskItem>,
    task_sender: Sender<TaskEvent>,
    task_receiver: Receiver<TaskEvent>,
    next_task_id: u64,
    toast: Option<Toast>,
    toast_serial: u64,
    modal: Option<Modal>,
    new_draft: Option<NewArchiveDraft>,
    new_password: Entity<InputState>,
    new_name: Entity<InputState>,
    new_comment: Entity<InputState>,
    new_advanced_open: bool,
    new_advanced_base_width: Option<f32>,
    level_slider: Entity<SliderState>,
    icon_size_slider: Entity<SliderState>,
    password_input: Entity<InputState>,
    exclude_input: Entity<InputState>,
    settings_exclude_input: Entity<InputState>,
    /// 自定义强调色的 `#RRGGBB` 输入框；仅在色板选中“自定义”时显示。
    accent_input: Entity<InputState>,
    /// 是否停留在“自定义”模式。输入框清空后仍保持展开，方便继续输入；
    /// 选任意预设色时退出。
    accent_customizing: bool,
    password_book: PasswordBook,
    password_new: Entity<InputState>,
    password_note: Entity<InputState>,
    password_reveal: bool,
    /// 密码弹窗中“从密码本选择”列表是否展开。
    password_picker_open: bool,
    /// 密码弹窗中的密码本列表默认显示明文，可手动隐藏。
    password_picker_reveal: bool,
    recovery_path: Option<PathBuf>,
    recovery_mode: RecoveryUiMode,
    recovery_dictionary: Vec<String>,
    recovery_dictionary_path: Option<PathBuf>,
    recovery_mask: Entity<InputState>,
    recovery_charset: Entity<InputState>,
    recovery_min: u8,
    recovery_max: u8,
    recovery_threads: usize,
    recovery_running: bool,
    recovery_paused: bool,
    recovery_attempts: u64,
    recovery_total: u64,
    recovery_result: Option<String>,
    recovery_error: Option<String>,
    recovery_control: RecoveryControl,
    recovery_run_id: u64,
    recovery_sender: Sender<RecoveryEvent>,
    recovery_receiver: Receiver<RecoveryEvent>,
    rename_input: Entity<InputState>,
    comment_input: Entity<InputState>,
    hash_batch_paths: Vec<PathBuf>,
    hash_batch_algorithms: Vec<HashAlgorithm>,
    hash_batch_results: Vec<HashBatchItem>,
    hash_batch_running: bool,
    hash_batch_progress: (usize, usize),
    hash_batch_error: Option<String>,
    hash_batch_expected: HashMap<String, String>,
    hash_verify_input: Entity<InputState>,
    hash_export_format: HashExportFormat,
    hash_selected_row: Option<usize>,
    hash_context_menu: Option<HashContextMenu>,
    hash_batch_run_id: u64,
    hash_batch_sender: Sender<HashBatchEvent>,
    hash_batch_receiver: Receiver<HashBatchEvent>,
    crypt_state: Option<crypt_view::CryptState>,
    signature_state: Option<signature_view::SignatureState>,
    preview: PreviewState,
    preview_sender: Sender<PreviewEvent>,
    preview_receiver: Receiver<PreviewEvent>,
    open_sender: Sender<OpenEntryEvent>,
    open_receiver: Receiver<OpenEntryEvent>,
    preview_ready: bool,
    last_title: String,
    /// 构造窗口时使用的标题栏模式（GPUI 的透明标题栏只能在创建时指定）。
    custom_titlebar: bool,
    /// 独立功能窗口标记；None 表示主窗口。
    feature_window: Option<FeatureWindow>,
    /// 独立窗口内“开始压缩”后的结果状态。
    feature_result: Option<FeatureOutcome>,
    /// 当前窗口句柄；用于压缩完成后自动关闭独立新建窗口。
    window_handle: AnyWindowHandle,
}

#[derive(Debug)]
struct PreviewEvent {
    generation: u64,
    entry: usize,
    result: Result<PreviewContent, String>,
}

#[derive(Debug)]
struct OpenEntryEvent {
    name: String,
    result: Result<(), String>,
}

impl MainView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        initial_path: Option<PathBuf>,
        new_source: Option<PathBuf>,
        new_output: Option<PathBuf>,
    ) -> Self {
        Self::build(window, cx, initial_path, new_source, new_output, None)
    }

    /// 创建一个只包含单个功能页的独立窗口。
    pub fn new_feature(
        window: &mut Window,
        cx: &mut Context<Self>,
        feature: FeatureWindow,
        new_sources: Vec<PathBuf>,
        new_output: Option<PathBuf>,
    ) -> Self {
        let mut view = Self::build(window, cx, None, None, None, Some(feature));
        match feature {
            FeatureWindow::NewArchive => {
                view.init_new_archive_draft(new_sources, new_output, window, cx)
            }
            FeatureWindow::PasswordRecovery => {
                view.init_password_recovery(cx);
                if let Some(path) = new_sources.into_iter().next() {
                    view.recovery_path = Some(path);
                }
            }
            FeatureWindow::Hash => {
                view.init_hash(cx);
                for path in new_sources {
                    if !view.hash_batch_paths.contains(&path) {
                        view.hash_batch_paths.push(path);
                    }
                }
                if view.settings.hash.auto_start && !view.hash_batch_paths.is_empty() {
                    view.start_hash_batch(cx);
                }
            }
            FeatureWindow::Crypt => view.init_crypt(window, cx, new_sources),
            FeatureWindow::Signature => view.init_signature(window, cx, new_sources),
        }
        view
    }

    fn build(
        window: &mut Window,
        cx: &mut Context<Self>,
        initial_path: Option<PathBuf>,
        new_source: Option<PathBuf>,
        new_output: Option<PathBuf>,
        feature_window: Option<FeatureWindow>,
    ) -> Self {
        let settings = Settings::load();
        let theme_mode = ThemeMode::from_setting(&settings.view.theme);
        let skin = Skin::from_setting(&settings.view.theme_skin);
        let accent = theme::parse_hex_color(&settings.view.theme_accent);
        let accent_customizing = !settings.view.theme_accent.trim().is_empty();
        let dark = theme_mode.is_dark(window.appearance());
        theme::set_ui_font_size(settings.view.font_size);
        theme::apply(cx, dark, skin, accent);
        let palette = Palette::for_skin(dark, skin).with_accent(accent);
        let language = Language::from_setting(&settings.general.language);

        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if language == Language::En {
                "Search in archive…  Ctrl+F"
            } else {
                tr(language, "在压缩包内查找…  Ctrl+F")
            })
        });
        let new_password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr(language, "可选密码"))
        });
        let new_name =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(language, "归档名称")));
        let new_comment = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr(language, "压缩包注释（可选）")));
        let level_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(9.0)
                .step(1.0)
                .default_value(5.0)
        });
        let icon_size = settings.view.thumbnail_size.clamp(64.0, 200.0);
        let icon_size_slider = cx.new(|_| {
            SliderState::new()
                .min(64.0)
                .max(200.0)
                .step(4.0)
                .default_value(icon_size)
        });
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr(language, "输入密码"))
        });
        let exclude_input = cx.new(|cx| {
            InputState::new(window, cx).default_value(settings.compression.exclude.clone())
        });
        let settings_exclude_input = cx.new(|cx| {
            InputState::new(window, cx).default_value(settings.compression.exclude.clone())
        });
        let accent_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(settings.view.theme_accent.clone())
                .placeholder("#RRGGBB")
        });
        let password_new = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr(language, "输入新密码"))
        });
        let password_note =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(language, "备注（可选）")));
        let password_book = PasswordBook::load_default();
        let recovery_mask = cx.new(|cx| InputState::new(window, cx).default_value("?l?l?d?d"));
        let recovery_charset = cx.new(|cx| {
            InputState::new(window, cx).default_value("abcdefghijklmnopqrstuvwxyz0123456789")
        });
        let rename_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(language, "新条目路径")));
        let comment_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(language, "压缩包注释")));
        let hash_verify_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(
                language,
                "粘贴期望的哈希值或校验和文件内容，自动匹配下方结果",
            ))
        });
        let hash_algorithms = hash_algorithms_from_settings(&settings);

        let (task_sender, task_receiver) = unbounded();
        let (recovery_sender, recovery_receiver) = unbounded();
        let (hash_batch_sender, hash_batch_receiver) = unbounded();
        let (preview_sender, preview_receiver) = unbounded();
        let (open_sender, open_receiver) = unbounded();
        let focus_handle = cx.focus_handle();
        let custom_titlebar = settings.view.use_custom_titlebar;
        let file_view = FileViewMode::from_setting(&settings.view.file_list_view);
        let settings_page = SettingsPage::ALL
            .get(settings.ui.settings_page)
            .copied()
            .unwrap_or(SettingsPage::General);
        let initial_page = feature_window
            .map(FeatureWindow::page)
            .unwrap_or(Page::Main);

        let mut view = Self {
            focus_handle,
            palette,
            theme_mode,
            skin,
            settings,
            language,
            page: initial_page,
            menu_open: false,
            menu_submenu: None,
            menu_hover_serial: 0,
            dropdown: None,
            dropdown_bounds: HashMap::new(),
            settings_page,
            archive: None,
            selected: None,
            multi_selected: HashSet::new(),
            archive_menu: None,
            file_view,
            current_dir: String::new(),
            expanded: HashSet::new(),
            sort_column: SortColumn::Name,
            sort_direction: SortDirection::Asc,
            search,
            search_query: String::new(),
            rows: Vec::new(),
            row_sizes: Rc::new(Vec::new()),
            list_scroll: VirtualListScrollHandle::new(),
            table_scroll: ScrollHandle::new(),
            hash_table_scroll: ScrollHandle::new(),
            tree_scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            table_scroll_bounds: None,
            h_scroll_drag: None,
            tasks: Vec::new(),
            task_sender,
            task_receiver,
            next_task_id: 1,
            toast: None,
            toast_serial: 0,
            modal: None,
            new_draft: None,
            new_password,
            new_name,
            new_comment,
            new_advanced_open: false,
            new_advanced_base_width: None,
            level_slider,
            icon_size_slider,
            password_input,
            exclude_input,
            settings_exclude_input,
            accent_input,
            accent_customizing,
            password_book,
            password_new,
            password_note,
            password_reveal: false,
            password_picker_open: false,
            password_picker_reveal: true,
            recovery_path: None,
            recovery_mode: RecoveryUiMode::Dictionary,
            recovery_dictionary: Vec::new(),
            recovery_dictionary_path: None,
            recovery_mask,
            recovery_charset,
            recovery_min: 1,
            recovery_max: 6,
            recovery_threads: std::thread::available_parallelism()
                .map(|value| value.get())
                .unwrap_or(4)
                .min(16),
            recovery_running: false,
            recovery_paused: false,
            recovery_attempts: 0,
            recovery_total: 0,
            recovery_result: None,
            recovery_error: None,
            recovery_control: RecoveryControl::new(),
            recovery_run_id: 0,
            recovery_sender,
            recovery_receiver,
            rename_input,
            comment_input,
            hash_batch_paths: Vec::new(),
            hash_batch_algorithms: hash_algorithms,
            hash_batch_results: Vec::new(),
            hash_batch_running: false,
            hash_batch_progress: (0, 0),
            hash_batch_error: None,
            hash_batch_expected: HashMap::new(),
            hash_verify_input,
            hash_export_format: HashExportFormat::Sha256Sum,
            hash_selected_row: None,
            hash_context_menu: None,
            hash_batch_run_id: 0,
            hash_batch_sender,
            hash_batch_receiver,
            crypt_state: None,
            signature_state: None,
            preview: PreviewState::default(),
            preview_sender,
            preview_receiver,
            open_sender,
            open_receiver,
            preview_ready: true,
            last_title: feature_window
                .map(|feature| feature.title_for(language).to_string())
                .unwrap_or_else(|| "RarkZip".to_string()),
            custom_titlebar,
            feature_window,
            feature_result: None,
            window_handle: window.window_handle(),
        };

        cx.subscribe(&view.search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = this.search.read(cx).value().to_string();
                this.rebuild_rows();
                this.selected = None;
                this.multi_selected.clear();
                this.archive_menu = None;
                this.refresh_preview(cx);
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&view.password_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_password(cx);
            }
        })
        .detach();

        cx.subscribe(
            &view.settings_exclude_input,
            |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.settings.compression.exclude =
                        this.settings_exclude_input.read(cx).value().to_string();
                    this.save_settings();
                }
            },
        )
        .detach();

        cx.subscribe(&view.accent_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = this.accent_input.read(cx).value().to_string();
                this.apply_accent_text(text, cx);
            }
        })
        .detach();

        cx.subscribe(
            &view.hash_verify_input,
            |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.hash_verify_input.read(cx).value().to_string();
                    this.hash_batch_expected = hash_expectations_from_text(&text);
                    cx.notify();
                }
            },
        )
        .detach();

        window.focus(&view.focus_handle, cx);
        let weak_for_close = cx.entity().downgrade();
        let is_feature_window = view.feature_window.is_some();
        window.on_window_should_close(&*cx, move |window, cx| {
            let _ = weak_for_close.update(cx, |view, _| {
                if let Some(feature) = view.feature_window {
                    view.save_feature_window_state(window, feature);
                    if view.recovery_running {
                        view.recovery_control.cancel();
                    }
                    if let Some(state) = &view.crypt_state {
                        state
                            .cancel
                            .store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                } else {
                    view.save_window_state(window);
                }
            });
            true
        });
        eprintln!(
            "RarkZip start: page=Main settings_page=General archive={}",
            initial_path
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "-".to_string())
        );
        cx.subscribe(&view.level_slider, |this, _, event: &SliderEvent, cx| {
            let value = match event {
                SliderEvent::Change(value) | SliderEvent::Release(value) => *value,
            };
            let level = match value {
                SliderValue::Single(value) => value.round() as u8,
                SliderValue::Range(_, value) => value.round() as u8,
            };
            if let Some(draft) = &mut this.new_draft {
                draft.level = level.min(9);
            }
            cx.notify();
        })
        .detach();

        cx.subscribe(
            &view.icon_size_slider,
            |this, _, event: &SliderEvent, cx| {
                let value = match event {
                    SliderEvent::Change(value) | SliderEvent::Release(value) => *value,
                };
                let size = match value {
                    SliderValue::Single(value) => value,
                    SliderValue::Range(_, value) => value,
                }
                .clamp(64.0, 200.0)
                .round();
                this.settings.view.thumbnail_size = size;
                this.save_settings();
                cx.notify();
            },
        )
        .detach();

        view.start_poll_loop(cx);
        view.refresh_preview(cx);

        if is_feature_window {
            return view;
        }

        if let Ok(page) = std::env::var("RARKZIP_START_PAGE") {
            match page.as_str() {
                "settings" => view.page = Page::Settings,
                "tasks" => view.page = Page::Tasks,
                _ => {}
            }
        }
        if let Ok(modal) = std::env::var("RARKZIP_START_MODAL") {
            match modal.as_str() {
                "new" => view.open_new_archive_modal(window, cx),
                "password-manager" => view.open_password_manager(window, cx),
                "recovery" => view.open_password_recovery(window, cx),
                "hash-batch" => view.open_hash_batch(cx),
                "crypt" => view.open_crypt_tool(cx),
                "signature" => view.open_signature_tool(cx),
                "columns" => view.open_columns(cx),
                "toolbar" => view.open_toolbar_settings(cx),
                _ => {}
            }
        }

        if let Some(path) = initial_path {
            view.open_path(path, None, cx);
        }
        if new_source.is_some() || new_output.is_some() {
            view.open_new_archive_with(window, cx, new_source.into_iter().collect(), new_output);
        }
        view
    }

    fn start_poll_loop(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(90))
                .await;
            let alive = weak
                .update(cx, |view, cx| {
                    view.drain_events(cx);
                    true
                })
                .unwrap_or(false);
            if !alive {
                break;
            }
        })
        .detach();
    }

    fn drain_events(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        while let Ok(event) = self.task_receiver.try_recv() {
            self.handle_task_event(event, cx);
            changed = true;
        }
        while let Ok(event) = self.recovery_receiver.try_recv() {
            self.handle_recovery_event(event, cx);
            changed = true;
        }
        while let Ok(event) = self.hash_batch_receiver.try_recv() {
            self.handle_hash_batch_event(event, cx);
            changed = true;
        }
        if self.drain_crypt_events(cx) {
            changed = true;
        }
        if self.drain_signature_events(cx) {
            changed = true;
        }
        while let Ok(event) = self.open_receiver.try_recv() {
            match event.result {
                Ok(()) => self.show_toast(
                    crate::i18n::tr_fmt(self.language, "已用系统程序打开：{}", &[&event.name]),
                    ToastKind::Info,
                    cx,
                ),
                Err(error) => self.show_toast(
                    crate::i18n::tr_fmt(self.language, "打开文件失败：{}", &[&error]),
                    ToastKind::Error,
                    cx,
                ),
            }
            changed = true;
        }
        while let Ok(event) = self.preview_receiver.try_recv() {
            if event.generation == self.preview.generation
                && self.preview.entry == Some(event.entry)
            {
                match event.result {
                    Ok(PreviewContent::Image { path, dimensions }) => {
                        self.preview.image_path = Some(path);
                        self.preview.text = None;
                        self.preview.dimensions = dimensions;
                        self.preview.error = None;
                    }
                    Ok(PreviewContent::Text(text)) => {
                        self.preview.image_path = None;
                        self.preview.dimensions = None;
                        self.preview.text = Some(text);
                        self.preview.error = None;
                    }
                    Err(error) => {
                        self.preview.image_path = None;
                        self.preview.text = None;
                        self.preview.dimensions = None;
                        self.preview.error = Some(error);
                    }
                }
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn handle_task_event(&mut self, event: TaskEvent, cx: &mut Context<Self>) {
        match event {
            TaskEvent::Progress {
                id,
                phase,
                percent,
                detail,
            } => {
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
                    task.phase = phase.to_string();
                    task.progress = percent;
                    if !detail.is_empty() {
                        task.detail = detail;
                    }
                }
            }
            TaskEvent::Warn { id, message } => {
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
                    task.detail = message;
                }
            }
            TaskEvent::PasswordPrompt {
                id,
                prompt,
                responder,
            } => {
                let cancelled = self
                    .tasks
                    .iter()
                    .find(|task| task.id == id)
                    .is_some_and(|task| task.cancel.load(Ordering::Relaxed));
                // 主窗口一次只显示一个密码框；另一个任务已经在等密码时，
                // 放弃这一个，避免两个工作线程互相等待。
                let already_prompting = matches!(
                    &self.modal,
                    Some(Modal::Password {
                        pending: PendingAction::Prompt { .. },
                        ..
                    })
                );
                if cancelled || already_prompting {
                    let _ = responder.send(None);
                } else {
                    let waiting_phase = self.localized("等待输入").to_string();
                    let retry_error = (prompt.attempt > 1)
                        .then(|| self.localized("密码错误，请重试").to_string());
                    if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
                        // 不使用含“密码”的阶段名，避免任务卡片把等待中的
                        // 密码请求误当成后台自动试密。
                        task.phase = waiting_phase;
                        task.detail = prompt.message.clone();
                    }
                    self.modal = Some(Modal::Password {
                        archive: prompt.archive.clone(),
                        pending: PendingAction::Prompt {
                            task_id: id,
                            responder,
                        },
                        error: retry_error,
                        message: Some(prompt.message.clone()),
                    });
                    self.password_picker_open = false;
                    self.password_picker_reveal = true;
                }
            }
            TaskEvent::Finished { id, result } => {
                self.finish_task(id, result, cx);
            }
        }
        cx.notify();
    }

    fn finish_task(&mut self, id: u64, result: JobResult, cx: &mut Context<Self>) {
        self.dismiss_prompt_for_task(id);
        let cancel_state = self
            .tasks
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.cancel.load(Ordering::Relaxed));
        if cancel_state != Some(false) {
            if cancel_state == Some(true) {
                self.set_task_cancelled(id);
            }
            cx.notify();
            return;
        }
        match result {
            JobResult::Open {
                path,
                password,
                result,
            } => match result {
                Ok(info) => {
                    self.set_task_completed(
                        id,
                        crate::i18n::tr_fmt(
                            self.language,
                            "{} 项 · 原始 {}",
                            &[&info.file_count(), &format_size(info.total_size())],
                        ),
                    );
                    self.install_archive(path, info, password, cx);
                    self.page = Page::Main;
                }
                Err(error) if error.is_password_related() => {
                    self.set_task_failed(id, self.localized("需要密码"));
                    self.show_password_modal(path.clone(), PendingAction::Open { path }, None, cx);
                }
                Err(error) => {
                    self.set_task_failed(id, error.to_string());
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "打开失败：{}", &[&error]),
                        ToastKind::Error,
                        cx,
                    );
                }
            },
            JobResult::Extract { path, result } => match result {
                Ok(outcome) => {
                    let detail = crate::i18n::tr_fmt(
                        self.language,
                        "{} 个文件 · {} · 嵌套 {} 个",
                        &[
                            &outcome.files,
                            &format_size(outcome.bytes),
                            &outcome.nested_archives,
                        ],
                    );
                    self.set_task_completed(id, detail);
                    if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
                        task.dest = Some(outcome.dest.clone());
                    }
                    if self.settings.extraction.open_folder_after {
                        let _ = open::that(&outcome.dest);
                    }
                    self.show_toast(
                        crate::i18n::tr_fmt(
                            self.language,
                            "解压完成：{} → {}",
                            &[&path.display(), &outcome.dest.display()],
                        ),
                        ToastKind::Success,
                        cx,
                    );
                }
                Err(EngineError::Cancelled) => {
                    self.set_task_cancelled(id);
                }
                Err(error) if error.is_password_related() => {
                    self.set_task_failed(id, self.localized("需要密码"));
                    if let Some(task) = self.tasks.iter().find(|task| task.id == id) {
                        if let Some(RetrySpec::Extract {
                            path: archive,
                            options,
                        }) = &task.retry
                        {
                            let mut options = options.clone();
                            options.password = None;
                            self.show_password_modal(
                                archive.clone(),
                                PendingAction::Extract {
                                    path: archive.clone(),
                                    options,
                                },
                                None,
                                cx,
                            );
                        }
                    }
                }
                Err(error) => {
                    self.set_task_failed(id, error.to_string());
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "解压失败：{}", &[&error]),
                        ToastKind::Error,
                        cx,
                    );
                }
            },
            JobResult::Create {
                password, result, ..
            } => {
                let standalone = self.feature_window == Some(FeatureWindow::NewArchive);
                match result {
                    Ok(outcome) => {
                        self.set_task_completed(id, create_detail(&outcome, self.language));
                        self.show_toast(
                            crate::i18n::tr_fmt(
                                self.language,
                                "已创建 {}",
                                &[&outcome.dest.display()],
                            ),
                            ToastKind::Success,
                            cx,
                        );
                        if standalone {
                            // 独立新建窗口：压缩完成后直接关闭，不再停留在结果页。
                            self.feature_result = Some(FeatureOutcome::Created(outcome.dest));
                            self.close_after_create(cx);
                        } else {
                            self.open_path_with_password(outcome.dest, password, cx);
                        }
                    }
                    Err(EngineError::Cancelled) => {
                        self.set_task_cancelled(id);
                        if standalone {
                            self.feature_result = Some(FeatureOutcome::Cancelled);
                        }
                    }
                    Err(error) => {
                        self.set_task_failed(id, error.to_string());
                        if standalone {
                            self.feature_result = Some(FeatureOutcome::Failed(error.to_string()));
                        }
                        self.show_toast(
                            crate::i18n::tr_fmt(self.language, "压缩失败：{}", &[&error]),
                            ToastKind::Error,
                            cx,
                        );
                    }
                }
            }
            JobResult::Verify { path, result } => match result {
                Ok(report) => {
                    self.set_task_completed(
                        id,
                        crate::i18n::tr_fmt(
                            self.language,
                            "{} · {} 项 · {}",
                            &[
                                &path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().to_string())
                                    .unwrap_or_default(),
                                &report.entries,
                                &format_size(report.bytes),
                            ],
                        ),
                    );
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "校验通过 · {} 项", &[&report.entries]),
                        ToastKind::Success,
                        cx,
                    );
                }
                Err(error) if error.is_password_related() => {
                    self.set_task_failed(id, self.localized("需要密码"));
                    if let Some(task) = self.tasks.iter().find(|task| task.id == id) {
                        if let Some(RetrySpec::Verify { path, .. }) = &task.retry {
                            self.show_password_modal(
                                path.clone(),
                                PendingAction::Verify { path: path.clone() },
                                None,
                                cx,
                            );
                        }
                    }
                }
                Err(EngineError::Cancelled) => {
                    self.set_task_cancelled(id);
                }
                Err(error) => {
                    self.set_task_failed(id, error.to_string());
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "校验失败：{}", &[&error]),
                        ToastKind::Error,
                        cx,
                    );
                }
            },
            JobResult::Hash {
                path,
                algorithm,
                result,
            } => match result {
                Ok(hash) => {
                    self.set_task_completed(
                        id,
                        format!("{} · {}", algorithm.label(), short_hash(&hash)),
                    );
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "哈希完成：{}", &[&path.display()]),
                        ToastKind::Success,
                        cx,
                    );
                }
                Err(EngineError::Cancelled) => {
                    self.set_task_cancelled(id);
                }
                Err(error) => {
                    self.set_task_failed(id, error.to_string());
                    self.show_toast(
                        crate::i18n::tr_fmt(self.language, "哈希失败：{}", &[&error]),
                        ToastKind::Error,
                        cx,
                    );
                }
            },
        }
    }

    fn set_task_completed(&mut self, id: u64, detail: String) {
        let phase = self.localized("完成").to_string();
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.status = TaskStatus::Completed;
            task.progress = 100.0;
            task.phase = phase;
            task.detail = detail;
        }
    }

    fn set_task_cancelled(&mut self, id: u64) {
        let cancelled = self.localized("已取消").to_string();
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.status = TaskStatus::Cancelled;
            task.phase = cancelled.clone();
            task.detail = cancelled;
        }
    }

    fn set_task_failed(&mut self, id: u64, message: impl Into<String>) {
        let phase = self.localized("失败").to_string();
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            let message = message.into();
            task.status = TaskStatus::Failed;
            task.phase = phase;
            task.detail = message;
        }
    }

    fn install_archive(
        &mut self,
        path: PathBuf,
        info: ArchiveInfo,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let tree = build_tree(&info);
        let root = single_root(&info);
        self.current_dir = root.clone().unwrap_or_default();
        self.expanded.clear();
        self.expanded.insert(String::new());
        if let Some(root) = &root {
            self.expanded.insert(root.clone());
        }
        self.selected = None;
        self.multi_selected.clear();
        self.archive_menu = None;
        self.preview = PreviewState::default();
        self.archive = Some(ArchiveState {
            path: path.clone(),
            info,
            password,
            tree,
        });
        if self.settings.advanced.history {
            self.settings.add_recent(&path);
        }
        self.save_settings();
        self.rebuild_rows();
        self.refresh_preview(cx);
        cx.notify();
    }

    // Placeholder implementations are added in the following stages.
    fn open_path(&mut self, path: PathBuf, password: Option<String>, cx: &mut Context<Self>) {
        self.open_path_with_password(path, password, cx);
    }

    fn open_path_with_password(
        &mut self,
        path: PathBuf,
        password: Option<String>,
        _cx: &mut Context<Self>,
    ) {
        let id = self.next_task_id;
        self.next_task_id += 1;
        let mut task = TaskItem::new(
            id,
            crate::i18n::tr_fmt(
                self.language,
                "打开 {}",
                &[&path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default()],
            ),
            Some(RetrySpec::Open {
                path: path.clone(),
                password: password.clone(),
            }),
            self.language,
        );
        task.detail = path.display().to_string();
        self.tasks.insert(0, task);
        let sender = self.task_sender.clone();
        let language = self.language;
        std::thread::spawn(move || {
            let mut resolved = password;
            let mut result = open_archive(
                &path,
                &OpenOptions {
                    password: resolved.clone(),
                    codepage: Codepage::Auto,
                },
            );

            // 头加密的 7z / 损坏前缀等：先试空密码，再按密码本顺序自动试密。
            if matches!(&result, Err(error) if error.is_password_related()) && resolved.is_some() {
                if let Ok(info) = open_archive(
                    &path,
                    &OpenOptions {
                        password: None,
                        codepage: Codepage::Auto,
                    },
                ) {
                    resolved = None;
                    result = Ok(info);
                }
            }
            if matches!(&result, Err(error) if error.is_password_related())
                && rarkzip_engine::supports_quick_password_test(&path)
            {
                let _ = sender.send(TaskEvent::Progress {
                    id,
                    phase: tr(language, "尝试密码"),
                    percent: 0.0,
                    detail: tr(language, "正在按密码本顺序自动尝试…").to_string(),
                });
                let book = PasswordBook::load_default();
                if let Ok(Some(found)) = book.try_all(&path) {
                    resolved = Some(found.clone());
                    result = open_archive(
                        &path,
                        &OpenOptions {
                            password: Some(found),
                            codepage: Codepage::Auto,
                        },
                    );
                }
            }

            let _ = sender.send(TaskEvent::Finished {
                id,
                result: JobResult::Open {
                    path,
                    password: resolved,
                    result,
                },
            });
        });
    }

    fn show_password_modal(
        &mut self,
        archive: PathBuf,
        pending: PendingAction,
        error: Option<String>,
        _cx: &mut Context<Self>,
    ) {
        // 已有任务在等待密码回复时，不要用普通密码框覆盖它，否则该任务
        // 的工作线程会一直阻塞在密码请求上。
        let prompt_open = matches!(
            &self.modal,
            Some(Modal::Password {
                pending: PendingAction::Prompt { .. },
                ..
            })
        );
        if prompt_open && !matches!(&pending, PendingAction::Prompt { .. }) {
            return;
        }
        self.modal = Some(Modal::Password {
            archive,
            pending,
            error,
            message: None,
        });
        self.password_picker_open = false;
        self.password_picker_reveal = true;
    }

    fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind, cx: &mut Context<Self>) {
        self.toast_serial += 1;
        let serial = self.toast_serial;
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            serial,
        });
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(4200))
                .await;
            let _ = weak.update(cx, |view, cx| {
                if view
                    .toast
                    .as_ref()
                    .is_some_and(|toast| toast.serial == serial)
                {
                    view.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn rebuild_rows(&mut self) {
        let Some(archive) = &self.archive else {
            self.rows.clear();
            self.row_sizes = Rc::new(Vec::new());
            return;
        };
        let mut rows = Vec::new();
        let searching = !self.search_query.trim().is_empty();
        if searching {
            let query = self.search_query.to_lowercase();
            let mut entries: Vec<usize> = archive
                .info
                .entries
                .iter()
                .filter(|entry| entry.path.to_lowercase().contains(&query))
                .map(|entry| entry.index)
                .collect();
            sort_entries(
                &archive.info,
                &mut entries,
                self.sort_column,
                self.sort_direction,
                self.language,
            );
            rows.extend(entries.into_iter().map(Row::Entry));
        } else {
            let mut entries: Vec<usize> = archive
                .info
                .entries
                .iter()
                .filter(|entry| parent_of(&entry.path) == self.current_dir)
                .map(|entry| entry.index)
                .collect();
            sort_entries(
                &archive.info,
                &mut entries,
                self.sort_column,
                self.sort_direction,
                self.language,
            );
            rows.extend(entries.into_iter().map(Row::Entry));
        }
        self.rows = rows;
        // 行高 32px、高亮块 29px：上下各留 1.5px，相邻选中行之间才有缝隙，
        // 与资源管理器一致。整行仍然是点击目标。
        self.row_sizes = Rc::new(
            std::iter::repeat_n(
                size(px(1.0), px(crate::components::ROW_HEIGHT - 3.0)),
                self.rows.len(),
            )
            .collect(),
        );
    }

    fn set_sort(&mut self, column: SortColumn) {
        if self.sort_column == column {
            self.sort_direction = match self.sort_direction {
                SortDirection::Asc => SortDirection::Desc,
                SortDirection::Desc => SortDirection::Asc,
            };
        } else {
            self.sort_column = column;
            self.sort_direction = SortDirection::Asc;
        }
        self.rebuild_rows();
    }

    pub(crate) fn table_width(&self) -> f32 {
        let hidden = &self.settings.view.hidden_columns;
        let mut total = 240.0f32;
        for key in [
            SortColumn::Original,
            SortColumn::Compressed,
            SortColumn::Type,
            SortColumn::Modified,
            SortColumn::Method,
            SortColumn::Encryption,
            SortColumn::Crc,
            SortColumn::Attributes,
            SortColumn::Comment,
            SortColumn::Extra,
        ] {
            if hidden.iter().any(|hidden| hidden == key.key()) {
                continue;
            }
            total += self
                .settings
                .view
                .column_widths
                .get(key.key())
                .copied()
                .unwrap_or_else(|| default_column_width(key.key()));
        }
        total
    }

    pub(crate) fn move_column(
        &mut self,
        source: SortColumn,
        target: SortColumn,
        cx: &mut Context<Self>,
    ) {
        if source == target {
            return;
        }
        let source_key = source.key();
        let target_key = target.key();
        let order = &mut self.settings.view.column_order;
        let Some(index) = order.iter().position(|key| key == source_key) else {
            return;
        };
        let moved = order.remove(index);
        let target_index = order
            .iter()
            .position(|key| key == target_key)
            .unwrap_or(order.len());
        order.insert(target_index, moved);
        self.save_settings();
        cx.notify();
    }

    fn refresh_preview(&mut self, _cx: &mut Context<Self>) {
        self.preview.generation += 1;
        self.preview.image_path = None;
        self.preview.text = None;
        self.preview.dimensions = None;
        self.preview.error = None;
        // 面板收起时不做抽取；重新打开时会再次触发 refresh_preview。
        if !self.settings.view.preview_enabled {
            self.preview.entry = None;
            return;
        }
        let Some(archive) = &self.archive else {
            self.preview.entry = None;
            return;
        };
        let Some(index) = self.selected else {
            self.preview.entry = None;
            return;
        };
        self.preview.entry = Some(index);
        let Some(entry) = archive.info.find(index) else {
            return;
        };
        if entry.is_dir {
            return;
        }
        let is_text = is_text_name(&entry.path);
        if !is_text && !is_image_name(&entry.path) {
            return;
        }
        if is_text && entry.size > TEXT_PREVIEW_MAX_FILE_SIZE {
            self.preview.error = Some(self.localized("文件较大，未生成文本预览").to_string());
            return;
        }
        if let Some(path) = self.preview.cache.get(&index).filter(|path| path.exists()) {
            if is_text {
                match read_text_preview(path, self.language) {
                    Ok(text) => self.preview.text = Some(text),
                    Err(error) => self.preview.error = Some(error),
                }
            } else {
                self.preview.image_path = Some(path.clone());
                self.preview.dimensions = image::image_dimensions(path).ok();
            }
            return;
        }
        if archive.info.encrypted && archive.password.is_none() {
            self.preview.error = Some(
                self.localized("加密条目：解压时输入密码后可预览")
                    .to_string(),
            );
            return;
        }
        if !self.preview_ready {
            self.preview.error = Some(self.localized("预览功能初始化中…").to_string());
            return;
        }
        let generation = self.preview.generation;
        let sender = self.preview_sender.clone();
        let archive_path = archive.path.clone();
        let password = archive.password.clone();
        let entry_path = entry.path.clone();
        let cache_path = preview_cache_path(&archive_path, index, &entry_path);
        let language = self.language;
        std::thread::spawn(move || {
            let result = if is_text {
                load_text_preview(
                    &archive_path,
                    password.as_deref(),
                    index,
                    &entry_path,
                    &cache_path,
                    language,
                )
            } else {
                load_image_preview(
                    &archive_path,
                    password.as_deref(),
                    index,
                    &entry_path,
                    &cache_path,
                )
            };
            let _ = sender.send(PreviewEvent {
                generation,
                entry: index,
                result,
            });
        });
    }

    /// 列表/图标共用的点击选择；Ctrl 保留并切换多选。
    fn select_entry_with_modifiers(
        &mut self,
        index: usize,
        modifiers: &Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.archive_menu = None;
        if modifiers.control {
            if self.multi_selected.is_empty() {
                if let Some(current) = self.selected {
                    self.multi_selected.insert(current);
                }
            }
            if !self.multi_selected.remove(&index) {
                self.multi_selected.insert(index);
                self.selected = Some(index);
            } else if self.selected == Some(index) {
                self.selected = self.multi_selected.iter().next().copied();
            }
        } else {
            self.multi_selected.clear();
            self.selected = Some(index);
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    /// 当前应参与批量操作的全部条目索引。
    fn selected_indices(&self) -> Vec<usize> {
        if self.multi_selected.is_empty() {
            self.selected.into_iter().collect()
        } else {
            let mut indices: Vec<usize> = self.multi_selected.iter().copied().collect();
            indices.sort_unstable();
            indices
        }
    }

    fn visible_entry_indices(&self) -> Vec<usize> {
        self.rows.iter().map(|Row::Entry(index)| *index).collect()
    }

    fn select_all_visible(&mut self, cx: &mut Context<Self>) {
        self.multi_selected = self.visible_entry_indices().into_iter().collect();
        self.selected = self.multi_selected.iter().next().copied();
        self.refresh_preview(cx);
        cx.notify();
    }

    fn open_archive_context_menu(
        &mut self,
        index: Option<usize>,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        match index {
            Some(index) => {
                if !self.multi_selected.contains(&index) {
                    self.multi_selected.clear();
                    self.selected = Some(index);
                }
            }
            None => {
                self.multi_selected.clear();
                self.selected = None;
            }
        }
        self.archive_menu = Some(ArchiveContextMenu {
            x,
            y,
            target: index
                .map(ContextTarget::Row)
                .unwrap_or(ContextTarget::Blank),
        });
        self.refresh_preview(cx);
        cx.notify();
    }

    fn toggle_tree_panel(&mut self, cx: &mut Context<Self>) {
        self.settings.view.show_tree = !self.settings.view.show_tree;
        self.save_settings();
        cx.notify();
    }

    fn toggle_preview_panel(&mut self, cx: &mut Context<Self>) {
        self.settings.view.preview_enabled = !self.settings.view.preview_enabled;
        self.save_settings();
        if self.settings.view.preview_enabled {
            self.refresh_preview(cx);
        }
        cx.notify();
    }

    fn toggle_comment_panel(&mut self, cx: &mut Context<Self>) {
        self.settings.view.show_comment = !self.settings.view.show_comment;
        self.save_settings();
        cx.notify();
    }

    fn set_icon_size(&mut self, size: f32, window: &mut Window, cx: &mut Context<Self>) {
        let size = size.clamp(64.0, 200.0).round();
        self.settings.view.thumbnail_size = size;
        self.icon_size_slider
            .update(cx, |state, cx| state.set_value(size, window, cx));
        self.save_settings();
        cx.notify();
    }

    fn set_file_view(&mut self, view: FileViewMode, cx: &mut Context<Self>) {
        if self.file_view == view {
            return;
        }
        self.file_view = view;
        self.settings.view.file_list_view = view.as_setting().to_string();
        self.save_settings();
        self.archive_menu = None;
        cx.notify();
    }

    fn navigate_to(&mut self, dir: String, cx: &mut Context<Self>) {
        self.current_dir = dir.clone();
        if !dir.is_empty() {
            self.expanded.insert(dir);
        }
        self.selected = None;
        self.multi_selected.clear();
        self.archive_menu = None;
        self.refresh_preview(cx);
        self.rebuild_rows();
        cx.notify();
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if !self.current_dir.is_empty() {
            let parent = parent_of(&self.current_dir);
            self.navigate_to(parent, cx);
        }
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.dismiss_modal();
        self.new_draft = None;
        cx.notify();
    }

    /// 关闭弹窗；如果关闭的是运行中任务的密码请求，通知工作线程放弃。
    fn dismiss_modal(&mut self) {
        if let Some(Modal::Password {
            pending: PendingAction::Prompt { responder, .. },
            ..
        }) = self.modal.clone()
        {
            let _ = responder.send(None);
        }
        self.modal = None;
        self.password_picker_open = false;
    }

    fn dismiss_prompt_for_task(&mut self, task_id: u64) {
        if let Some(Modal::Password {
            pending:
                PendingAction::Prompt {
                    task_id: pending_id,
                    responder,
                },
            ..
        }) = self.modal.clone()
        {
            if pending_id == task_id {
                let _ = responder.send(None);
                self.modal = None;
                self.password_picker_open = false;
            }
        }
    }

    fn close_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(feature) = self.feature_window {
            self.save_feature_window_state(window, feature);
            window.remove_window();
            return;
        }
        self.page = Page::Main;
        self.dismiss_modal();
        self.new_draft = None;
        cx.notify();
    }

    fn open_file_dialog(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let archive_filter = self.localized("压缩包");
        let picked = crate::components::file_dialog(move || {
            rfd::FileDialog::new()
                .add_filter(
                    archive_filter,
                    &[
                        "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "tgz", "tbz", "txz",
                        "tzst", "zipx",
                    ],
                )
                .pick_file()
        });
        if let Some(path) = picked {
            self.open_path(path, None, cx);
        }
    }

    pub(crate) fn close_current_archive(&mut self, cx: &mut Context<Self>) {
        if self.archive.take().is_none() {
            return;
        }
        self.current_dir.clear();
        self.expanded.clear();
        self.selected = None;
        self.multi_selected.clear();
        self.archive_menu = None;
        self.preview = PreviewState::default();
        self.search_query.clear();
        self.rebuild_rows();
        self.page = Page::Main;
        self.show_toast(self.localized("已关闭压缩包"), ToastKind::Info, cx);
    }

    pub(crate) fn open_new_window(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let persisted = Settings::load();
        let width = persisted.ui.window_width.clamp(520.0, 3840.0);
        let height = persisted.ui.window_height.clamp(420.0, 2160.0);
        let custom_titlebar = self.settings.view.use_custom_titlebar;
        let window_bounds = WindowBounds::Windowed(Bounds {
            origin: point(px(80.0), px(80.0)),
            size: size(px(width), px(height)),
        });
        let dark = self.palette.dark;
        let window_background = theme::window_background_alt();
        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            window_background,
            titlebar: Some(TitlebarOptions {
                title: Some("RarkZip".into()),
                appears_transparent: custom_titlebar,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        match cx.open_window(options, move |window, cx| {
            // 新窗口也要先开底材：根容器是透明的，不铺 Mica 就会露出窗口的默认底色。
            crate::material::setup(crate::material::hwnd_of(window), dark, true);
            cx.new(|cx| MainView::new(window, cx, None, None, None))
        }) {
            Ok(_) => {}
            Err(error) => self.show_toast(
                crate::i18n::tr_fmt(self.language, "新建窗口失败：{}", &[&error]),
                ToastKind::Error,
                cx,
            ),
        }
    }

    /// 以独立系统窗口打开密码恢复 / 文件哈希 / 新建压缩包。
    pub(crate) fn open_feature_window(
        &mut self,
        feature: FeatureWindow,
        sources: Vec<PathBuf>,
        output: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        // 从磁盘读取最新尺寸：主窗口内存中的 Settings 可能早于其他窗口刚保存的尺寸。
        let persisted = Settings::load();
        self.settings.ui.window_sizes = persisted.ui.window_sizes.clone();
        let (width, height) = persisted.window_size(feature.key(), feature.size());
        let (min_width, min_height) = feature.min_size();
        let width = width.max(min_width);
        let height = height.max(min_height);
        let custom_titlebar = self.settings.view.use_custom_titlebar;
        let dark = self.palette.dark;
        let window_background = theme::window_background();
        let bounds = WindowBounds::centered(size(px(width), px(height)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            window_background,
            titlebar: Some(TitlebarOptions {
                title: Some(feature.title_for(self.language).into()),
                appears_transparent: custom_titlebar,
                traffic_light_position: None,
            }),
            window_min_size: Some(size(px(min_width), px(min_height))),
            ..Default::default()
        };
        match cx.open_window(options, move |window, cx| {
            // 工具窗口的内容直接铺在材质上，窗口本身必须先拿到 Mica 与正确的深浅。
            crate::material::setup(crate::material::hwnd_of(window), dark, false);
            cx.new(|cx| MainView::new_feature(window, cx, feature, sources.clone(), output.clone()))
        }) {
            Ok(handle) => {
                // 独立窗口是模态工作流的入口，聚焦到新窗口。
                let _ = handle.update(cx, |_, window, _| window.activate_window());
            }
            Err(error) => {
                self.show_toast(
                    crate::i18n::tr_fmt(self.language, "无法打开窗口：{}", &[&error]),
                    ToastKind::Error,
                    cx,
                );
            }
        }
    }

    /// 关闭独立功能窗口；主窗口内调用时退回主页面。
    pub(crate) fn close_feature_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(feature) = self.feature_window {
            self.save_feature_window_state(window, feature);
            window.remove_window();
        } else {
            self.page = Page::Main;
            cx.notify();
        }
    }

    /// 压缩任务完成后关闭独立新建窗口（任务回调中没有 `&mut Window`）。
    fn close_after_create(&mut self, cx: &mut Context<Self>) {
        let _ = self
            .window_handle
            .update(cx, |_, window, _| window.remove_window());
    }

    /// 保存设置前合并磁盘上的窗口尺寸，避免主窗口旧副本覆盖其他窗口刚保存的尺寸。
    pub(crate) fn save_settings(&mut self) {
        let latest = Settings::load();
        self.settings.ui.window_sizes = latest.ui.window_sizes;
        // 位置只由关闭窗口时写入；合并磁盘值，避免其他设置保存把最新位置覆盖掉。
        self.settings.ui.window_x = latest.ui.window_x;
        self.settings.ui.window_y = latest.ui.window_y;
        let _ = self.settings.save();
    }

    fn save_window_state(&mut self, window: &Window) {
        // 只记住普通窗口的位置与尺寸；最大化/全屏不覆盖上次的调整结果。
        if let WindowBounds::Windowed(bounds) = window.window_bounds() {
            let x = bounds.origin.x.as_f32();
            let y = bounds.origin.y.as_f32();
            let width = bounds.size.width.as_f32();
            let height = bounds.size.height.as_f32();
            self.settings.ui.window_x = Some(x);
            self.settings.ui.window_y = Some(y);
            self.settings.ui.window_width = width;
            self.settings.ui.window_height = height;
            // 只合并位置与尺寸，避免用旧的内存副本覆盖其他窗口刚保存的尺寸。
            let _ = Settings::persist_main_window_bounds(x, y, width, height);
        }
    }

    fn save_feature_window_state(&mut self, window: &Window, feature: FeatureWindow) {
        if let WindowBounds::Windowed(bounds) = window.window_bounds() {
            let width = bounds.size.width.as_f32();
            let height = bounds.size.height.as_f32();
            self.settings
                .remember_window_size(feature.key(), width, height);
            let _ = Settings::persist_window_size(feature.key(), width, height);
        }
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.language = language;
        self.settings.general.language = language.as_setting().to_string();
        let placeholder = if language == Language::Zh {
            self.localized("在压缩包内查找…  Ctrl+F")
        } else {
            "Search in archive…  Ctrl+F"
        };
        self.search.update(cx, |state, cx| {
            state.set_placeholder(placeholder, window, cx);
        });
        self.save_settings();
        cx.notify();
    }

    /// 按当前皮肤 + 自定义强调色重建调色板与 GPUI Kit 语义主题。
    fn apply_palette(&mut self, dark: bool, cx: &mut Context<Self>) {
        let accent = theme::parse_hex_color(&self.settings.view.theme_accent);
        theme::apply(cx, dark, self.skin, accent);
        self.palette = Palette::for_skin(dark, self.skin).with_accent(accent);
    }

    /// 输入框里的 `#RRGGBB` 变化时即时应用；空串表示回到皮肤预设。
    /// 未输满 6 位时先不动现有强调色，避免边打字边闪。
    fn apply_accent_text(&mut self, text: String, cx: &mut Context<Self>) {
        let text = text.trim();
        let next = if text.is_empty() {
            String::new()
        } else if let Some(hex) = theme::parse_hex_color(text) {
            format!("#{hex:06X}")
        } else {
            return;
        };
        if self.settings.view.theme_accent == next {
            return;
        }
        self.settings.view.theme_accent = next;
        let dark = self.palette.dark;
        self.apply_palette(dark, cx);
        self.save_settings();
        cx.notify();
    }

    fn set_skin(&mut self, skin: Skin, window: &mut Window, cx: &mut Context<Self>) {
        self.skin = skin;
        self.settings.view.theme_skin = skin.as_setting().to_string();
        // 选预设色就是退出自定义：否则自定义值会永远盖住预设。
        self.settings.view.theme_accent.clear();
        self.accent_customizing = false;
        self.accent_input
            .update(cx, |state, cx| state.set_value(String::new(), window, cx));
        let dark = self.theme_mode.is_dark(window.appearance());
        self.apply_palette(dark, cx);
        self.save_settings();
        cx.notify();
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.palette.dark;
        self.theme_mode = if dark {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        self.settings.view.theme = self.theme_mode.as_setting().to_string();
        self.apply_palette(!dark, cx);
        crate::material::sync_dark_if_changed(crate::material::hwnd_of(window), !dark);
        self.save_settings();
        window.set_window_title(&self.window_title());
        cx.notify();
    }

    fn set_theme_mode(&mut self, mode: ThemeMode, window: &mut Window, cx: &mut Context<Self>) {
        self.theme_mode = mode;
        self.settings.view.theme = mode.as_setting().to_string();
        let dark = mode.is_dark(window.appearance());
        self.apply_palette(dark, cx);
        crate::material::sync_dark_if_changed(crate::material::hwnd_of(window), dark);
        self.save_settings();
        cx.notify();
    }

    fn window_title(&self) -> String {
        if let Some(feature) = self.feature_window {
            return feature.title_for(self.language).to_string();
        }
        match &self.archive {
            Some(archive) => format!(
                "RarkZip — {}",
                archive
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
            None => "RarkZip".to_string(),
        }
    }

    fn running_tasks(&self) -> usize {
        self.tasks.iter().filter(|task| task.is_running()).count()
    }
}

fn parent_of(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default()
}

fn single_root(info: &ArchiveInfo) -> Option<String> {
    let mut root: Option<String> = None;
    let mut has_nested = false;
    for entry in &info.entries {
        let first = entry.path.split('/').next()?.to_string();
        if entry.path.contains('/') {
            has_nested = true;
        } else if !entry.is_dir {
            return None;
        }
        match &root {
            Some(existing) if existing != &first => return None,
            None => root = Some(first),
            _ => {}
        }
    }
    has_nested.then_some(root?).filter(|root| !root.is_empty())
}

fn build_tree(info: &ArchiveInfo) -> DirNode {
    let mut root = DirNode::default();
    for entry in &info.entries {
        let components: Vec<String> = entry
            .path
            .split('/')
            .filter(|part| !part.is_empty())
            .map(ToString::to_string)
            .collect();
        if components.is_empty() {
            continue;
        }
        let parent_components = if entry.is_dir {
            components.as_slice()
        } else {
            &components[..components.len() - 1]
        };
        let mut node = &mut root;
        for component in parent_components {
            node = node
                .children
                .entry(component.clone())
                .or_insert_with(|| DirNode {
                    path: String::new(),
                    children: BTreeMap::new(),
                    direct_files: 0,
                    total_files: 0,
                });
        }
        if !entry.is_dir {
            node.direct_files += 1;
        }
    }
    assign_paths(&mut root, String::new());
    root.count_files();
    root
}

fn assign_paths(node: &mut DirNode, prefix: String) {
    let keys: Vec<String> = node.children.keys().cloned().collect();
    for key in keys {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}/{key}")
        };
        if let Some(child) = node.children.get_mut(&key) {
            child.path = path.clone();
            assign_paths(child, path);
        }
    }
}

fn sort_entries(
    info: &ArchiveInfo,
    entries: &mut [usize],
    column: SortColumn,
    direction: SortDirection,
    language: Language,
) {
    entries.sort_by(|left, right| {
        let a = info.find(*left);
        let b = info.find(*right);
        let ordering = match (a, b) {
            (Some(a), Some(b)) => {
                if column == SortColumn::Name {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
                } else {
                    b.is_dir.cmp(&a.is_dir).then_with(|| match column {
                        SortColumn::Compressed => a.compressed_size.cmp(&b.compressed_size),
                        SortColumn::Original => a.size.cmp(&b.size),
                        SortColumn::Type => {
                            entry_kind_label(a, language).cmp(&entry_kind_label(b, language))
                        }
                        SortColumn::Modified => a.modified.cmp(&b.modified),
                        SortColumn::Method => a.method.cmp(&b.method),
                        SortColumn::Encryption => a.encrypted.cmp(&b.encrypted),
                        SortColumn::Crc => a.crc32.cmp(&b.crc32),
                        SortColumn::Attributes => a.is_symlink.cmp(&b.is_symlink),
                        SortColumn::Comment => a.comment.cmp(&b.comment),
                        SortColumn::Extra => a.encrypted.cmp(&b.encrypted),
                        SortColumn::Name => std::cmp::Ordering::Equal,
                    })
                }
            }
            _ => std::cmp::Ordering::Equal,
        };
        if direction == SortDirection::Asc {
            ordering
        } else {
            ordering.reverse()
        }
    });
}

pub(crate) fn entry_kind_label(entry: &rarkzip_engine::ArchiveEntry, language: Language) -> String {
    if entry.is_dir {
        return tr(language, "文件夹").to_string();
    }
    std::path::Path::new(&entry.path)
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_uppercase())
        .filter(|ext| !ext.is_empty())
        .unwrap_or_else(|| tr(language, "文件").to_string())
}

pub(crate) fn default_column_width(key: &str) -> f32 {
    match key {
        "original" | "compressed" => 72.0,
        "kind" => 62.0,
        "modified" => 90.0,
        "method" => 66.0,
        "encryption" => 54.0,
        "crc" => 74.0,
        "attributes" => 58.0,
        "comment" | "extra" => 70.0,
        _ => 80.0,
    }
}

fn is_image_name(name: &str) -> bool {
    matches!(
        Path::new(name)
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tiff" | "tif" | "heic")
    )
}

/// 文本预览最多读取的体积。超过后不再抽取，避免把 GB 级日志拖进临时目录。
const TEXT_PREVIEW_MAX_FILE_SIZE: u64 = 8 * 1024 * 1024;
/// 预览面板较窄，只需开头一小段；正文、行数和单行长度都收紧。
const TEXT_PREVIEW_LIMITS: TextReadLimits = TextReadLimits {
    max_bytes: 256 * 1024,
    max_lines: 2000,
    max_line_chars: 1200,
};

/// 独立文本查看器允许抽取的最大条目体积。
const TEXT_VIEWER_MAX_FILE_SIZE: u64 = 32 * 1024 * 1024;
/// 查看器读取/解码上限；编辑器本身可处理约 5 万行。
const TEXT_VIEWER_LIMITS: TextReadLimits = TextReadLimits {
    max_bytes: 4 * 1024 * 1024,
    max_lines: 50_000,
    max_line_chars: 8000,
};

#[derive(Debug, Clone, Copy)]
struct TextReadLimits {
    max_bytes: usize,
    max_lines: usize,
    max_line_chars: usize,
}

/// 常见文本扩展名，以及没有扩展名的常见文本文件。
fn is_text_name(name: &str) -> bool {
    let path = Path::new(name);
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if file_name.starts_with(".env")
        || matches!(
            file_name.as_str(),
            "makefile"
                | "dockerfile"
                | "gemfile"
                | "rakefile"
                | "procfile"
                | "readme"
                | "license"
                | "licence"
                | "changelog"
                | "authors"
                | "notice"
                | "copying"
                | ".gitignore"
                | ".gitattributes"
                | ".editorconfig"
                | ".dockerignore"
                | ".npmrc"
                | ".nvmrc"
                | ".prettierrc"
                | ".eslintrc"
                | ".babelrc"
        )
    {
        return true;
    }
    matches!(
        path.extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some(
            "txt"
                | "text"
                | "md"
                | "markdown"
                | "mdx"
                | "rst"
                | "log"
                | "json"
                | "jsonl"
                | "jsonc"
                | "xml"
                | "xsl"
                | "xslt"
                | "svg"
                | "yaml"
                | "yml"
                | "toml"
                | "ini"
                | "cfg"
                | "conf"
                | "config"
                | "properties"
                | "env"
                | "csv"
                | "tsv"
                | "html"
                | "htm"
                | "xhtml"
                | "css"
                | "scss"
                | "sass"
                | "less"
                | "js"
                | "mjs"
                | "cjs"
                | "jsx"
                | "ts"
                | "tsx"
                | "vue"
                | "svelte"
                | "rs"
                | "c"
                | "h"
                | "cc"
                | "cpp"
                | "cxx"
                | "hpp"
                | "hh"
                | "java"
                | "kt"
                | "kts"
                | "cs"
                | "go"
                | "py"
                | "pyw"
                | "rb"
                | "php"
                | "swift"
                | "m"
                | "mm"
                | "lua"
                | "pl"
                | "pm"
                | "sh"
                | "bash"
                | "zsh"
                | "fish"
                | "bat"
                | "cmd"
                | "ps1"
                | "psm1"
                | "sql"
                | "r"
                | "dart"
                | "scala"
                | "clj"
                | "cljs"
                | "ex"
                | "exs"
                | "erl"
                | "hrl"
                | "hs"
                | "nim"
                | "zig"
                | "v"
                | "asm"
                | "s"
                | "diff"
                | "patch"
                | "tex"
                | "bib"
                | "gradle"
                | "lock"
                | "mod"
                | "sum"
                | "pem"
        )
    )
}

/// 预览面板的单行排版较窄，把制表符展开成空格；查看器则保留制表符交给编辑器。
fn read_text_preview(path: &Path, language: Language) -> Result<TextPreview, String> {
    read_text_file(path, TEXT_PREVIEW_LIMITS, language, true)
}

/// 从已抽取到临时目录的文件里读一段文本。识别 BOM（UTF-8 / UTF-16），
/// 其余按 UTF-8、GBK 依次尝试；含 NUL 且没有 UTF-16 BOM 的文件按二进制处理。
fn read_text_file(
    path: &Path,
    limits: TextReadLimits,
    language: Language,
    expand_tabs: bool,
) -> Result<TextPreview, String> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(limits.max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut truncated = bytes.len() > limits.max_bytes;
    if truncated {
        bytes.truncate(limits.max_bytes);
    }
    let Some((decoded, encoding)) = decode_text_bytes(&bytes) else {
        return Err(tr(language, "该文件不是可显示的文本").to_string());
    };
    let mut content = String::with_capacity(decoded.len());
    let mut lines = 0usize;
    for raw_line in decoded.lines() {
        if lines >= limits.max_lines {
            truncated = true;
            break;
        }
        let expanded = if expand_tabs {
            raw_line.replace('\t', "    ")
        } else {
            raw_line.to_string()
        };
        let mut line = expanded
            .chars()
            .filter(|ch| !ch.is_control() || (!expand_tabs && *ch == '\t'))
            .collect::<String>();
        if line.chars().count() > limits.max_line_chars {
            line = line.chars().take(limits.max_line_chars).collect();
            truncated = true;
        }
        content.push_str(&line);
        content.push('\n');
        lines += 1;
    }
    if lines == 0 {
        content = tr(language, "空文件").to_string();
        lines = 1;
    }
    Ok(TextPreview {
        content: SharedString::from(content),
        encoding,
        lines,
        truncated,
    })
}

/// 解码文本字节：优先识别 BOM（UTF-8 / UTF-16），其余按 UTF-8、GBK 依次尝试。
/// 含 NUL 且没有 UTF-16 BOM 的内容按二进制处理，返回 `None`。
fn decode_text_bytes(bytes: &[u8]) -> Option<(String, &'static str)> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some((decode_utf16(rest, true), "UTF-16 LE"));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Some((decode_utf16(rest, false), "UTF-16 BE"));
    }
    if bytes.iter().take(8192).any(|byte| *byte == 0) {
        return None;
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => Some((text.to_string(), "UTF-8")),
        // 截断点可能落在多字节字符中间：只损坏了尾部几个字节时仍按 UTF-8 显示。
        Err(error) if error.valid_up_to() + 3 >= bytes.len() => {
            Some((String::from_utf8_lossy(bytes).into_owned(), "UTF-8"))
        }
        Err(_) => {
            let (text, _, _) = encoding_rs::GBK.decode(bytes);
            Some((text.into_owned(), "GBK"))
        }
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units = bytes.chunks_exact(2).map(|pair| {
        if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        }
    });
    String::from_utf16_lossy(&units.collect::<Vec<_>>())
}

fn preview_cache_path(archive: &Path, index: usize, entry: &str) -> PathBuf {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    archive.hash(&mut hasher);
    let dir = std::env::temp_dir()
        .join("RarkZip")
        .join("preview")
        .join(format!("{:016x}", hasher.finish()));
    dir.join(entry.replace('/', std::path::MAIN_SEPARATOR_STR))
        .with_file_name(format!(
            "{}-{}",
            index,
            Path::new(entry)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "preview".to_string())
        ))
}

fn extract_entry(
    archive: &Path,
    password: Option<&str>,
    index: usize,
    entry: &str,
    target: &Path,
) -> Result<PathBuf, String> {
    let dir = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let options = ExtractOptions {
        mode: ExtractMode::Custom(dir.clone()),
        password: password.map(ToString::to_string),
        selected: Some(vec![index]),
        nested_depth: 0,
        propagate_motw: false,
        overwrite: true,
        ..Default::default()
    };
    rarkzip_engine::extract_archive_quiet(archive, &options, &rarkzip_engine::NoopSink)
        .map_err(|error| error.to_string())?;
    let extracted = dir.join(entry.replace('/', std::path::MAIN_SEPARATOR_STR));
    if extracted.exists() {
        std::fs::rename(&extracted, target).map_err(|error| error.to_string())?;
    }
    Ok(target.to_path_buf())
}

fn load_image_preview(
    archive: &Path,
    password: Option<&str>,
    index: usize,
    entry: &str,
    target: &Path,
) -> Result<PreviewContent, String> {
    let path = extract_entry(archive, password, index, entry, target)?;
    let dimensions = image::image_dimensions(&path).ok();
    Ok(PreviewContent::Image { path, dimensions })
}

fn load_text_preview(
    archive: &Path,
    password: Option<&str>,
    index: usize,
    entry: &str,
    target: &Path,
    language: Language,
) -> Result<PreviewContent, String> {
    let path = extract_entry(archive, password, index, entry, target)?;
    read_text_preview(&path, language).map(PreviewContent::Text)
}

fn short_hash(hash: &str) -> String {
    if hash.len() > 16 {
        format!("{}…", &hash[..16])
    } else {
        hash.to_string()
    }
}

fn create_detail(outcome: &CreateOutcome, language: Language) -> String {
    let mut detail = crate::i18n::tr_fmt(
        language,
        "{} 个文件 · {} → {} ({})",
        &[
            &outcome.entries,
            &format_size(outcome.source_bytes),
            &format_size(outcome.compressed_bytes),
            &outcome.ratio,
        ],
    );
    if outcome.volumes > 1 {
        detail.push_str(&crate::i18n::tr_fmt(
            language,
            " · {} 卷",
            &[&outcome.volumes],
        ));
    }
    detail
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.window_title();
        if title != self.last_title {
            window.set_window_title(&title);
            self.last_title = title;
        }
        if self.feature_window.is_some() {
            return self.render_feature_window(window, cx);
        }
        let palette = self.palette;
        let content = match self.page {
            Page::Main => self.render_main(window, cx),
            Page::Tasks => self.render_tasks(window, cx),
            Page::Settings => self.render_settings(window, cx),
            Page::NewArchive => self.render_new_archive_page(window, cx),
            Page::PasswordManager => self.render_password_manager_page(window, cx),
            Page::PasswordRecovery => self.render_password_recovery_page(cx),
            Page::Hash => self.render_hash_page(window, cx),
            Page::Crypt => self.render_crypt_page(window, cx),
            Page::Signature => self.render_signature_page(window, cx),
        };
        // 任务中心、设置以及各功能页使用整页布局，不再显示归档地址栏与搜索框；
        // 首页（未打开归档）也不再显示地址栏，直接进入卡片式开始页。
        let address_bar = (self.page == Page::Main && self.archive.is_some())
            .then(|| self.render_address_bar(window, cx));
        let archive_context = (self.page == Page::Main && self.archive_menu.is_some())
            .then(|| self.render_archive_context_menu(window, cx));
        let dropdown_overlay = self
            .dropdown
            .map(|kind| self.render_dropdown_overlay(kind, window, cx));
        let modal = self.modal.clone();
        let toast = self.toast.as_ref().map(|toast| ToastSnapshot {
            message: toast.message.clone(),
            kind: toast.kind,
        });
        div()
            .id("rarkzip-root")
            .track_focus(&self.focus_handle)
            .on_key_down(
                cx.listener(|this, event, window, cx| this.handle_key_down(event, window, cx)),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.handle_external_drop(paths.paths(), window, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.h_scroll_drag.is_some() {
                    this.update_h_scroll_drag(event.position.x.as_f32(), cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.h_scroll_drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.h_scroll_drag = None),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let over_bar = this
                    .table_scroll_bounds
                    .is_some_and(|bounds| bounds.contains(&event.position));
                this.handle_root_scroll(event, cx);
                if over_bar {
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            // 根容器是窗口壳：Mica 下用它让材质透出来，内容卡再浮在上面。
            .bg(palette.frame)
            .text_color(palette.text)
            .font_family(crate::theme::ui_font_family())
            .relative()
            .child(self.render_top_bar(window, cx))
            .when_some(address_bar, |this, address_bar| this.child(address_bar))
            // 状态栏已移除：选中统计并入文件工具栏右段，窗口底部不再有横条。
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(content),
            )
            .when_some(archive_context, |this, menu| this.child(menu))
            .when(self.menu_open, |this| {
                this.child(self.render_app_menu(window, cx))
            })
            .when_some(dropdown_overlay, |this, overlay| this.child(overlay))
            .when_some(toast, |this, toast| {
                this.child(render_toast(
                    &toast,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    }),
                ))
            })
            .when_some(modal, |this, modal| {
                this.child(self.render_modal(modal, window, cx))
            })
            .into_any_element()
    }
}

struct ToastSnapshot {
    message: String,
    kind: ToastKind,
}

fn start_action_card(
    palette: Palette,
    id: &'static str,
    icon: AnyElement,
    title: &'static str,
    subtitle: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .flex_1()
        .min_w(px(160.0))
        .max_w(px(280.0))
        .h(px(136.0))
        .rounded(px(crate::theme::RADIUS_MD))
        .border_1()
        .border_color(palette.line)
        .bg(palette.card)
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .hover(move |style| style.border_color(palette.accent))
        .on_click(on_click)
        .child(
            div()
                .w(px(44.0))
                .h(px(44.0))
                .rounded(px(10.0))
                .bg(palette.panel)
                .flex()
                .items_center()
                .justify_center()
                .child(icon),
        )
        .child(
            div()
                .mt(px(12.0))
                .text_size(crate::theme::font_px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(title),
        )
        .child(
            div()
                .mt(px(4.0))
                .text_size(crate::theme::font_px(12.0))
                .text_color(palette.sub)
                .text_center()
                .child(subtitle),
        )
        .into_any_element()
}

impl MainView {
    fn render_start_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let open_card = start_action_card(
            palette,
            "start-open",
            icon(IconName::FolderPlus, palette.accent, 24.0).into_any_element(),
            tr(self.language, "打开压缩包"),
            tr(self.language, "选择文件，或直接拖入窗口"),
            cx.listener(|this, _, window, cx| {
                this.open_file_dialog(window, cx);
            }),
        );
        let new_card = start_action_card(
            palette,
            "start-new",
            icon(IconName::Plus, palette.sub, 24.0).into_any_element(),
            tr(self.language, "新建压缩包"),
            tr(self.language, "添加文件并选择压缩格式"),
            cx.listener(|this, _, window, cx| {
                this.open_new_archive_modal(window, cx);
            }),
        );
        div()
            // 开始页独占剩余空间并双向居中。父容器是横向 flex，交叉轴不会自动拉伸，
            // 所以这里显式给满宽满高，否则内容会按内容高度塌到左侧。
            .flex()
            .flex_col()
            .flex_1()
            .w_full()
            .min_h_0()
            .items_center()
            .justify_center()
            // 开始页没有数据需要阅读，所以整页直接透材质，不再铺纸。
            .child(
                div()
                    .w_full()
                    .max_w(px(620.0))
                    .px(px(20.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(24.0))
                    .child(
                        div()
                            .flex()
                            .w_full()
                            .gap(px(16.0))
                            .child(open_card)
                            .child(new_card),
                    ),
            )
            .into_any_element()
    }

    fn render_feature_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(feature) = self.feature_window else {
            return div().into_any_element();
        };
        let palette = self.palette;
        let titlebar = self
            .custom_titlebar
            .then(|| self.render_feature_titlebar(feature, window, cx));
        let content = match feature {
            FeatureWindow::NewArchive => {
                if self.new_draft.is_some() {
                    self.render_new_archive_page(window, cx)
                } else {
                    self.render_new_archive_progress(window, cx)
                }
            }
            FeatureWindow::PasswordRecovery => self.render_password_recovery_page(cx),
            FeatureWindow::Hash => self.render_hash_page(window, cx),
            FeatureWindow::Crypt => self.render_crypt_page(window, cx),
            FeatureWindow::Signature => self.render_signature_page(window, cx),
        };
        // 独立窗口同样需要下拉层、模态框、Toast 与拖放处理，
        // 否则格式/算法下拉等控件会表现为“点了没反应”。
        let dropdown_overlay = self
            .dropdown
            .map(|kind| self.render_dropdown_overlay(kind, window, cx));
        let modal = self.modal.clone();
        let hash_menu = (feature == FeatureWindow::Hash)
            .then(|| self.hash_context_menu.clone())
            .flatten()
            .map(|menu| self.render_hash_context_menu(menu, window, cx));
        let toast = self.toast.as_ref().map(|toast| ToastSnapshot {
            message: toast.message.clone(),
            kind: toast.kind,
        });
        div()
            .id("rarkzip-feature-root")
            .track_focus(&self.focus_handle)
            .on_key_down(
                cx.listener(|this, event, window, cx| this.handle_key_down(event, window, cx)),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.handle_external_drop(paths.paths(), window, cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            // 独立功能窗口同样以窗口壳为底。
            .bg(palette.frame)
            .text_color(palette.text)
            .font_family(crate::theme::ui_font_family())
            .relative()
            .when_some(titlebar, |this, titlebar| this.child(titlebar))
            .child(div().flex_1().min_h_0().child(content))
            .when_some(dropdown_overlay, |this, overlay| this.child(overlay))
            .when_some(toast, |this, toast| {
                this.child(render_toast(
                    &toast,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    }),
                ))
            })
            .when_some(modal, |this, modal| {
                this.child(self.render_modal(modal, window, cx))
            })
            .when_some(hash_menu, |this, menu| this.child(menu))
            .into_any_element()
    }

    /// 独立“新建压缩包”窗口中的进度与结果视图。
    fn render_new_archive_progress(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.palette;
        let outcome = self.feature_result.clone();
        let body = if let Some(outcome) = outcome {
            let (icon_name, color, soft, title, detail, dest) = match &outcome {
                FeatureOutcome::Created(dest) => (
                    IconName::CircleCheck,
                    palette.ok,
                    palette.ok_soft,
                    self.localized("压缩包已创建"),
                    self.localized("压缩完成，可以打开查看内容。"),
                    Some(dest.clone()),
                ),
                FeatureOutcome::Failed(error) => (
                    IconName::CircleX,
                    palette.bad,
                    palette.bad_soft,
                    self.localized("压缩失败"),
                    error.as_str(),
                    None,
                ),
                FeatureOutcome::Cancelled => (
                    IconName::CircleX,
                    palette.muted,
                    palette.panel,
                    self.localized("已取消"),
                    self.localized("任务已停止，未完成的输出文件已清理。"),
                    None,
                ),
            };
            let open_button = dest.as_ref().map(|dest| {
                let dest = dest.clone();
                Button::new("feature-open-created")
                    .label(self.localized("打开压缩包"))
                    .primary()
                    .h(px(crate::components::CONTROL_HEIGHT))
                    .px(px(16.0))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(feature) = this.feature_window {
                            this.save_feature_window_state(window, feature);
                        }
                        this.feature_window = None;
                        this.page = Page::Main;
                        this.open_path_with_password(dest.clone(), None, cx);
                        window.set_window_title("RarkZip");
                        cx.notify();
                    }))
            });
            let retry = matches!(
                outcome,
                FeatureOutcome::Failed(_) | FeatureOutcome::Cancelled
            )
            .then(|| {
                Button::new("feature-retry")
                    .label(self.localized("返回"))
                    .outline()
                    .h(px(crate::components::CONTROL_HEIGHT))
                    .px(px(16.0))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.init_new_archive_draft(Vec::new(), None, window, cx);
                    }))
            });
            let close = Button::new("feature-close")
                .label(self.localized("关闭"))
                .outline()
                .h(px(crate::components::CONTROL_HEIGHT))
                .px(px(16.0))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_feature_window(window, cx);
                }));
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .p(px(30.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .w(px(48.0))
                                .h(px(48.0))
                                .flex_none()
                                .rounded(px(14.0))
                                .bg(soft)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(icon_name, color, 24.0)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(crate::theme::font_px(17.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(palette.text)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(crate::theme::font_px(13.0))
                                        .text_color(palette.sub)
                                        .child(detail.to_string()),
                                ),
                        ),
                )
                .when_some(dest, |this, dest| {
                    this.child(
                        div()
                            .px(px(14.0))
                            .py(px(10.0))
                            .rounded(px(9.0))
                            .border_1()
                            .border_color(palette.line)
                            .bg(palette.panel)
                            .font_family("Cascadia Mono")
                            .text_size(crate::theme::font_px(12.5))
                            .text_color(palette.text)
                            .child(dest.display().to_string()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.0))
                        .when_some(retry, |this, retry| this.child(retry))
                        .when_some(open_button, |this, open| this.child(open))
                        .child(close),
                )
                .into_any_element()
        } else {
            let task = self.tasks.first();
            let percent = task.map(|task| task.progress).unwrap_or(0.0);
            let phase = task
                .map(|task| task.phase.clone())
                .unwrap_or_else(|| self.localized("准备中").to_string());
            let detail = task.map(|task| task.detail.clone()).unwrap_or_default();
            let stop = task.is_some().then(|| {
                Button::new("feature-stop")
                    .label(self.localized("停止"))
                    .outline()
                    .h(px(crate::components::CONTROL_HEIGHT))
                    .px(px(16.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(task) = this.tasks.first() {
                            task.cancel.store(true, Ordering::Relaxed);
                        }
                        cx.notify();
                    }))
            });
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .p(px(30.0))
                .child(
                    div()
                        .text_size(crate::theme::font_px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text)
                        .child(self.localized("正在压缩")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(crate::theme::font_px(13.0))
                        .text_color(palette.sub)
                        .child(phase)
                        .child(format!("{percent:.0}%")),
                )
                .child(
                    div()
                        .h(px(8.0))
                        .w_full()
                        .rounded(px(999.0))
                        .bg(palette.line)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(percent / 100.0))
                                .rounded(px(999.0))
                                .bg(palette.accent),
                        ),
                )
                .child(
                    div()
                        .font_family("Cascadia Mono")
                        .text_size(crate::theme::font_px(12.5))
                        .text_color(palette.muted)
                        .child(detail),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .when_some(stop, |this, stop| this.child(stop)),
                )
                .into_any_element()
        };
        design::tool_shell(&palette, vec![body], None)
    }

    fn render_entry_list(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        if self.rows.is_empty() {
            return empty_panel(
                if self.search_query.trim().is_empty() {
                    self.localized("此文件夹为空")
                } else {
                    self.localized("没有匹配的条目")
                },
                &palette,
            )
            .into_any_element();
        }
        let view = cx.entity();
        v_virtual_list(
            view,
            "entry-list",
            self.row_sizes.clone(),
            |this, range, window, cx| {
                range
                    .map(|index| this.render_entry_row(index, window, cx))
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.list_scroll)
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_comment_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette;
        let Some(archive) = &self.archive else {
            return div().into_any_element();
        };
        if !self.settings.view.show_comment {
            return div().into_any_element();
        }
        let is_zip = archive.info.format.is_zip();
        let comment = archive
            .info
            .comment
            .as_ref()
            .filter(|comment| !comment.trim().is_empty())
            .cloned();
        if !is_zip && comment.is_none() {
            return div().into_any_element();
        }
        let shown = comment.unwrap_or_else(|| self.localized("暂无注释").to_string());
        let mut header = div().flex().items_center().justify_between().child(
            div()
                .font_family(crate::theme::ui_font_family())
                .text_size(crate::theme::font_px(11.5))
                .text_color(palette.sub)
                .child(self.localized("压缩包注释")),
        );
        if is_zip {
            header = header.child(
                Button::new("comment-edit")
                    .label(if shown == self.localized("暂无注释") {
                        self.localized("添加")
                    } else {
                        self.localized("编辑")
                    })
                    .ghost()
                    .small()
                    .h(px(24.0))
                    .px(px(8.0))
                    .text_size(crate::theme::font_px(11.5))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_comment_modal(window, cx);
                    })),
            );
        }
        div()
            .flex_shrink_0()
            .h(px(82.0))
            .border_t_1()
            .border_color(palette.line)
            .bg(palette.bar)
            .p(px(9.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .font_family(crate::theme::ui_font_family())
            .child(header)
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .font_family(crate::theme::ui_font_family())
                    .line_height(relative(1.5))
                    .text_size(crate::theme::font_px(12.5))
                    .text_color(palette.text)
                    .child(shown),
            )
            .into_any_element()
    }
}

fn render_toast(
    toast: &ToastSnapshot,
    palette: &Palette,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let (fg, bg, icon_name) = match toast.kind {
        ToastKind::Info => (palette.accent, palette.accent_soft, IconName::Info),
        ToastKind::Success => (palette.ok, palette.ok_soft, IconName::CircleCheck),
        ToastKind::Error => (palette.bad, palette.bad_soft, IconName::CircleX),
    };
    div()
        .absolute()
        .right(px(16.0))
        .bottom(px(44.0))
        .w(px(360.0))
        .rounded(px(11.0))
        .border_1()
        .border_color(palette.line)
        .bg(bg)
        .shadow_lg()
        .p(px(10.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(icon(icon_name, fg, 16.0))
        .child(
            div()
                .flex_1()
                .text_size(crate::theme::font_px(12.0))
                .text_color(palette.text)
                .child(toast.message.clone()),
        )
        .child(
            Button::new("toast-close")
                .icon(icon(IconName::X, palette.sub, 12.0))
                .ghost()
                .small()
                .on_click(on_close),
        )
        .into_any_element()
}

// The remaining stage-specific methods are implemented in app/impls.rs.
mod impls;

#[cfg(test)]
mod ui_tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use gpui_kit::{point, AppContext, Modifiers, TestAppContext, VisualTestContext};
    use rarkzip_engine::PasswordBook;

    use super::{MainView, Modal, PendingAction};

    struct LocalAppDataGuard {
        previous: Option<std::ffi::OsString>,
    }

    impl LocalAppDataGuard {
        fn set(path: &std::path::Path) -> Self {
            let previous = std::env::var_os("LOCALAPPDATA");
            std::env::set_var("LOCALAPPDATA", path);
            Self { previous }
        }
    }

    impl Drop for LocalAppDataGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var("LOCALAPPDATA", value),
                None => std::env::remove_var("LOCALAPPDATA"),
            }
        }
    }

    fn pump(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    /// 英文界面下逐页渲染设置页，覆盖所有翻译后的标签与布局。
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn settings_pages_render_in_english(cx: &mut TestAppContext) {
        use super::{Page, SettingsPage};

        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        let data_dir = temp.path().join("RarkZip");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(
            data_dir.join("settings.json"),
            r##"{"general":{"language":"en-US"},"view":{"theme_accent":"#C4314B"}}"##,
        )
        .unwrap();
        cx.update(gpui_kit::init);

        let (view, visual) =
            cx.add_window_view(|window, cx| MainView::new(window, cx, None, None, None));
        pump(visual);

        for page in SettingsPage::NAV_ORDER {
            visual.update_entity(&view, |view, cx| {
                view.page = Page::Settings;
                view.settings_page = page;
                cx.notify();
            });
            pump(visual);
        }
    }

    /// 自定义强调色在启动时直接进入调色板，并保持“自定义”模式展开输入框。
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn custom_accent_applies_to_palette(cx: &mut TestAppContext) {
        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        let data_dir = temp.path().join("RarkZip");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(
            data_dir.join("settings.json"),
            r##"{"view":{"theme_accent":"#C4314B"}}"##,
        )
        .unwrap();
        cx.update(gpui_kit::init);

        let (view, visual) =
            cx.add_window_view(|window, cx| MainView::new(window, cx, None, None, None));
        visual.update_entity(&view, |view, _| {
            assert!(view.accent_customizing);
            assert_eq!(view.palette.accent, crate::theme::color(0xC4314B));
        });
    }

    /// 主窗口密码弹窗：展开密码本并点击条目后，密码应送回等待中的任务。
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn password_modal_book_picker_sends_selected_password(cx: &mut TestAppContext) {
        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        cx.update(gpui_kit::init);

        let (view, visual) =
            cx.add_window_view(|window, cx| MainView::new(window, cx, None, None, None));
        pump(visual);

        let (responder, receiver) = crossbeam_channel::unbounded();
        let mut book = PasswordBook::load(temp.path().join("passwords.json"));
        book.add("book-pass", "测试密码");
        visual.update(|_, app| {
            view.update(app, |view, cx| {
                view.password_book = book;
                view.password_picker_open = false;
                view.modal = Some(Modal::Password {
                    archive: PathBuf::from("nested.rar"),
                    pending: PendingAction::Prompt {
                        task_id: 42,
                        responder,
                    },
                    error: None,
                    message: Some("嵌套压缩包需要密码".to_string()),
                });
                cx.notify();
            });
        });
        pump(visual);
        assert!(
            visual.read_entity(&view, |view, _| view.password_picker_reveal),
            "密码本列表应默认显示明文"
        );

        let toggle = visual
            .debug_bounds("password-book-toggle")
            .expect("主窗口密码本选择按钮未渲染");
        visual.simulate_click(
            point(toggle.center().x, toggle.center().y),
            Modifiers::default(),
        );
        pump(visual);
        assert!(
            visual.read_entity(&view, |view, _| view.password_picker_open),
            "主窗口密码本列表未展开"
        );

        let row = visual
            .debug_bounds("password-book-0")
            .expect("主窗口密码本条目未渲染");
        visual.simulate_click(point(row.center().x, row.center().y), Modifiers::default());
        pump(visual);

        assert!(
            visual.read_entity(&view, |view, _| view.modal.is_none()),
            "选择密码后密码弹窗未关闭"
        );
        assert_eq!(
            receiver.recv_timeout(Duration::from_millis(500)).unwrap(),
            Some("book-pass".to_string()),
            "选择密码后没有把密码送回任务线程"
        );
    }
}

#[cfg(test)]
mod new_archive_ui_tests {
    use std::time::{Duration, Instant};

    use gpui_kit::{point, AppContext, Modifiers, TestAppContext, VisualTestContext};

    use super::{FeatureWindow, MainView};

    struct LocalAppDataGuard {
        previous: Option<std::ffi::OsString>,
    }

    impl LocalAppDataGuard {
        fn set(path: &std::path::Path) -> Self {
            let previous = std::env::var_os("LOCALAPPDATA");
            std::env::set_var("LOCALAPPDATA", path);
            Self { previous }
        }
    }

    impl Drop for LocalAppDataGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var("LOCALAPPDATA", value),
                None => std::env::remove_var("LOCALAPPDATA"),
            }
        }
    }

    fn pump(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn new_archive_volume_size_dropdown_updates_draft(cx: &mut TestAppContext) {
        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        cx.update(gpui_kit::init);

        let source = temp.path().join("payload.txt");
        std::fs::write(&source, b"payload").unwrap();
        let (view, visual) = cx.add_window_view(|window, cx| {
            MainView::new_feature(
                window,
                cx,
                FeatureWindow::NewArchive,
                vec![source.clone()],
                Some(temp.path().to_path_buf()),
            )
        });
        pump(visual);

        visual.update(|window, app| {
            view.update(app, |view, cx| {
                view.new_name.update(cx, |state, cx| {
                    state.set_value("split.zip", window, cx);
                });
            });
        });
        pump(visual);

        let control = visual
            .debug_bounds("new-volume-size")
            .expect("分卷大小控件未渲染");
        visual.simulate_click(
            point(control.center().x, control.center().y),
            Modifiers::default(),
        );
        pump(visual);

        // 下拉预设索引 1 = 10 MB。
        let option = visual
            .debug_bounds("dropdown-new-volume-size-1")
            .expect("分卷大小下拉选项未渲染");
        visual.simulate_click(
            point(option.center().x, option.center().y),
            Modifiers::default(),
        );
        pump(visual);

        assert_eq!(
            visual.read_entity(&view, |view, _| view
                .new_draft
                .as_ref()
                .map(|draft| draft.volume_size_mb)),
            Some(10),
            "选择分卷大小后草稿未更新"
        );

        let create = visual
            .debug_bounds("new-create")
            .expect("开始压缩按钮未渲染");
        visual.simulate_click(
            point(create.center().x, create.center().y),
            Modifiers::default(),
        );

        // 开始压缩后应生成 split.zip.001，而不是单个 split.zip。
        let first_volume = temp.path().join("split.zip.001");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !first_volume.exists() {
            assert!(Instant::now() < deadline, "分卷压缩输出超时");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(first_volume.is_file());
        assert!(std::fs::metadata(&first_volume).unwrap().len() > 0);
        assert!(!temp.path().join("split.zip").exists());

        // 独立新建窗口应在压缩完成后自动关闭。
        let deadline = Instant::now() + Duration::from_secs(10);
        while !visual.cx.windows().is_empty() {
            visual
                .cx
                .executor()
                .advance_clock(Duration::from_millis(100));
            visual.cx.run_until_parked();
            assert!(Instant::now() < deadline, "压缩完成后新建窗口未自动关闭");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod crypt_ui_tests {
    use gpui_kit::{point, Modifiers, TestAppContext, VisualTestContext};

    use super::{FeatureWindow, MainView};

    struct LocalAppDataGuard {
        previous: Option<std::ffi::OsString>,
    }

    impl LocalAppDataGuard {
        fn set(path: &std::path::Path) -> Self {
            let previous = std::env::var_os("LOCALAPPDATA");
            std::env::set_var("LOCALAPPDATA", path);
            Self { previous }
        }
    }

    impl Drop for LocalAppDataGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var("LOCALAPPDATA", value),
                None => std::env::remove_var("LOCALAPPDATA"),
            }
        }
    }

    fn pump(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn crypt_window_renders_and_switches_tabs(cx: &mut TestAppContext) {
        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        cx.update(gpui_kit::init);

        let (_view, visual) = cx.add_window_view(|window, cx| {
            MainView::new_feature(window, cx, FeatureWindow::Crypt, Vec::new(), None)
        });
        pump(visual);
        assert!(
            visual.debug_bounds("crypt-root").is_some(),
            "加密窗口未渲染"
        );

        let tab = visual
            .debug_bounds("crypt-tab-text")
            .expect("文本页签未渲染");
        visual.simulate_click(point(tab.center().x, tab.center().y), Modifiers::default());
        pump(visual);
        assert!(
            visual.debug_bounds("crypt-encrypt-text").is_some(),
            "文本页未渲染加密按钮"
        );

        let tab = visual
            .debug_bounds("crypt-tab-stego")
            .expect("隐写页签未渲染");
        visual.simulate_click(point(tab.center().x, tab.center().y), Modifiers::default());
        pump(visual);
        assert!(
            visual.debug_bounds("crypt-stego-embed").is_some(),
            "隐写页未渲染制作按钮"
        );
    }
}

#[cfg(test)]
mod preview_tests {
    use super::{decode_text_bytes, is_text_name, read_text_preview, TEXT_PREVIEW_LIMITS};
    use crate::i18n::Language;

    #[test]
    fn recognises_common_text_names() {
        for name in [
            "readme.md",
            "notes.txt",
            "main.rs",
            "package.json",
            "settings.toml",
            "app.yaml",
            "build.sh",
            "Makefile",
            "LICENSE",
            "CHANGELOG",
            ".gitignore",
            ".env",
            "a/b/Cargo.lock",
        ] {
            assert!(is_text_name(name), "{name} 应识别为文本");
        }
        for name in ["photo.png", "archive.zip", "movie.mp4", "data.bin", "noext"] {
            assert!(!is_text_name(name), "{name} 不应识别为文本");
        }
    }

    #[test]
    fn decodes_utf8_with_and_without_bom() {
        let (text, encoding) = decode_text_bytes("你好，世界\nsecond line".as_bytes()).unwrap();
        assert_eq!(text, "你好，世界\nsecond line");
        assert_eq!(encoding, "UTF-8");

        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice("bom text".as_bytes());
        let (text, encoding) = decode_text_bytes(&with_bom).unwrap();
        assert_eq!(text, "bom text");
        assert_eq!(encoding, "UTF-8");
    }

    #[test]
    fn decodes_utf16_with_bom() {
        let mut little = vec![0xFF, 0xFE];
        for unit in "Windows 记事本".encode_utf16() {
            little.extend_from_slice(&unit.to_le_bytes());
        }
        let (text, encoding) = decode_text_bytes(&little).unwrap();
        assert_eq!(text, "Windows 记事本");
        assert_eq!(encoding, "UTF-16 LE");

        let mut big = vec![0xFE, 0xFF];
        for unit in "大端文本".encode_utf16() {
            big.extend_from_slice(&unit.to_be_bytes());
        }
        let (text, encoding) = decode_text_bytes(&big).unwrap();
        assert_eq!(text, "大端文本");
        assert_eq!(encoding, "UTF-16 BE");
    }

    #[test]
    fn falls_back_to_gbk_for_legacy_chinese() {
        let (bytes, _, _) = encoding_rs::GBK.encode("中文测试");
        let (text, encoding) = decode_text_bytes(&bytes).unwrap();
        assert_eq!(text, "中文测试");
        assert_eq!(encoding, "GBK");
    }

    #[test]
    fn reads_text_and_reports_lines() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("readme.md");
        std::fs::write(&path, "# 标题\nline two\n\tindented").unwrap();
        let preview = read_text_preview(&path, Language::Zh).unwrap();
        assert_eq!(preview.lines, 3);
        assert!(!preview.truncated);
        assert_eq!(preview.encoding, "UTF-8");
        assert!(preview.content.contains("    indented"));
    }

    #[test]
    fn refuses_binary_and_caps_line_count() {
        let temp = tempfile::tempdir().unwrap();
        let binary = temp.path().join("data.bin");
        std::fs::write(&binary, [0x50, 0x4B, 0x00, 0x03]).unwrap();
        assert!(read_text_preview(&binary, Language::Zh).is_err());

        let long = temp.path().join("long.txt");
        let body = "line\n".repeat(TEXT_PREVIEW_LIMITS.max_lines + 20);
        std::fs::write(&long, body).unwrap();
        let preview = read_text_preview(&long, Language::Zh).unwrap();
        assert_eq!(preview.lines, TEXT_PREVIEW_LIMITS.max_lines);
        assert!(preview.truncated);
    }
}

#[cfg(test)]
mod archive_preview_ui_tests {
    use std::time::{Duration, Instant};

    use gpui_kit::{AppContext, Modifiers, TestAppContext, VisualTestContext};
    use rarkzip_engine::create::{create_archive, CreateOptions};
    use rarkzip_engine::progress::NoopSink;
    use rarkzip_engine::OpenOptions;

    use super::MainView;

    struct LocalAppDataGuard {
        previous: Option<std::ffi::OsString>,
    }

    impl LocalAppDataGuard {
        fn set(path: &std::path::Path) -> Self {
            let previous = std::env::var_os("LOCALAPPDATA");
            std::env::set_var("LOCALAPPDATA", path);
            Self { previous }
        }
    }

    impl Drop for LocalAppDataGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var("LOCALAPPDATA", value),
                None => std::env::remove_var("LOCALAPPDATA"),
            }
        }
    }

    fn pump(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }

    /// 打开归档并选中常见文本文件时，预览面板应显示提取出来的文本，
    /// 而不是继续停在图像空态。
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn text_entry_renders_text_preview(cx: &mut TestAppContext) {
        let _serial = crate::UI_TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let temp = tempfile::tempdir().unwrap();
        let _env = LocalAppDataGuard::set(temp.path());
        let data_dir = temp.path().join("RarkZip");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(
            data_dir.join("settings.json"),
            r#"{"view":{"preview_enabled":true,"panels_defaulted":true}}"#,
        )
        .unwrap();
        cx.update(gpui_kit::init);

        let source_dir = temp.path().join("source");
        std::fs::create_dir_all(&source_dir).unwrap();
        let text_path = source_dir.join("readme.md");
        std::fs::write(&text_path, "# RarkZip preview\n\n常见文本文件。\n").unwrap();
        let archive_path = temp.path().join("demo.zip");
        create_archive(
            &[text_path],
            &archive_path,
            &CreateOptions::default(),
            &NoopSink,
        )
        .unwrap();
        let info = rarkzip_engine::open_archive(&archive_path, &OpenOptions::default()).unwrap();
        let index = info
            .entries
            .iter()
            .find(|entry| entry.path.ends_with("readme.md"))
            .map(|entry| entry.index)
            .expect("归档中没有 readme.md");

        let (view, visual) =
            cx.add_window_view(|window, cx| MainView::new(window, cx, None, None, None));
        pump(visual);
        visual.update_entity(&view, |view, cx| {
            view.install_archive(archive_path.clone(), info, None, cx);
            view.select_entry_with_modifiers(index, &Modifiers::default(), cx);
        });

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let ready = visual.update_entity(&view, |view, cx| {
                view.drain_events(cx);
                view.preview.text.is_some()
            });
            if ready {
                break;
            }
            assert!(Instant::now() < deadline, "文本预览提取超时");
            std::thread::sleep(Duration::from_millis(30));
        }
        pump(visual);

        assert!(
            visual.debug_bounds("preview-text-scroll").is_some(),
            "文本预览滚动区未渲染"
        );
        visual.update_entity(&view, |view, _| {
            let text = view.preview.text.as_ref().expect("缺少文本预览状态");
            assert_eq!(text.encoding, "UTF-8");
            assert_eq!(text.lines, 3);
            assert!(!text.truncated);
            assert!(text.content.contains("RarkZip preview"));
            assert!(text.content.contains("常见文本文件"));
        });

        let windows_before = visual.windows().len();
        visual.update_entity(&view, |view, cx| view.open_text_viewer(index, cx));
        assert_eq!(
            visual.windows().len(),
            windows_before + 1,
            "文本查看器窗口未打开"
        );
    }
}
