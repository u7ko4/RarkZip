use gpui_kit::component::{Theme, ThemeMode as ComponentThemeMode};
use gpui_kit::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// 用户设置的界面基准字号（px）。所有文字尺寸按 `size / 13` 等比缩放。
static UI_FONT_SIZE_BITS: AtomicU32 = AtomicU32::new(13.0_f32.to_bits());

pub fn set_ui_font_size(size: f32) {
    let clamped = if size.is_finite() {
        size.clamp(11.0, 17.0)
    } else {
        13.0
    };
    UI_FONT_SIZE_BITS.store(clamped.to_bits(), Ordering::Relaxed);
}

pub fn ui_font_size() -> f32 {
    let size = f32::from_bits(UI_FONT_SIZE_BITS.load(Ordering::Relaxed));
    if size.is_finite() {
        size.clamp(11.0, 17.0)
    } else {
        13.0
    }
}

/// 按设置中的界面字号缩放文字尺寸；非文字控件尺寸保持不变。
pub fn font_px(size: f32) -> Pixels {
    px(size * (ui_font_size() / 13.0))
}

// 圆角刻度：全站只保留三档，避免逐处拍脑袋取值。
// - `RADIUS_SM`：勾选框、标签、小图标按钮、≤24px 的控件
// - `RADIUS_MD`：按钮、输入框、列表行、卡片（26–32px 控件）
// - `RADIUS_LG`：弹窗、菜单、下拉等浮层
//
// 嵌套规则：浮层圆角 − 内边距 = 内部行圆角。`RADIUS_LG(12) - 4 = RADIUS_MD(8)`，
// 所以浮层内边距必须是 4px，否则内部行的圆角会和外框对不上。
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;

// Baseline compatibility tokens used by files that already referenced the
// shared typography/radius names before the WinUI redesign.
pub const RADIUS_CONTROL: f32 = RADIUS_MD;
pub const RADIUS_OVERLAY: f32 = RADIUS_LG;

/// 自定义标题栏高度。
///
/// 48 而不是系统 caption 的 36：这一行同时承载工具栏图标与窗口控制按钮，
/// 36 会让 32 的点击区上下只剩 2px，悬停高亮几乎贴边。
pub const TITLEBAR_HEIGHT: f32 = 48.0;
/// 标题文字尺寸：比正文略小，使用 Semibold。
pub const TITLEBAR_FONT_SIZE: f32 = 13.0;
/// 标题栏左侧应用/功能图标尺寸。
pub const TITLEBAR_ICON_SIZE: f32 = 16.0;

pub fn caption() -> Pixels {
    font_px(12.0)
}

pub fn body() -> Pixels {
    font_px(13.0)
}

pub fn subtitle() -> Pixels {
    font_px(16.0)
}

pub fn title() -> Pixels {
    font_px(19.0)
}

pub fn ui_font_family() -> &'static str {
    "Microsoft YaHei UI"
}

// ---------------------------------------------------------------------------
// Mica 材质
// ---------------------------------------------------------------------------
//
// Windows 11 的 Mica 由 DWM 提供（`DwmSetWindowAttribute` + `DWMSBT_MAINWINDOW`），
// gpui-pre 已封装为 `WindowBackgroundAppearance::MicaBackdrop`。
//
// 关键约束：Mica 只在 Win11 22000+ 存在，且"透明效果"关闭时无效。
// 在不支持的机器上开它会让窗口变成纯黑，所以必须先探测。

/// 当前系统能否使用 Mica。只在启动时探测一次。
static MICA_AVAILABLE: AtomicU32 = AtomicU32::new(u32::MAX);

/// 探测 Windows 版本是否支持 Mica（Win11 build 22000+）。
#[cfg(windows)]
fn detect_mica() -> bool {
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
    // RtlGetVersion 不受兼容性清单影响（GetVersionEx 会谎报 Win8.1）。
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` 是可写、大小已按结构体自身填好的栈变量，RtlGetVersion 只写入它。
    let status = unsafe { RtlGetVersion(&mut info) };
    status >= 0 && info.dwMajorVersion >= 10 && info.dwBuildNumber >= 22000
}

#[cfg(not(windows))]
fn detect_mica() -> bool {
    false
}

/// 系统是否支持 Mica（缓存探测结果）。
pub fn mica_available() -> bool {
    let cached = MICA_AVAILABLE.load(Ordering::Relaxed);
    if cached != u32::MAX {
        return cached != 0;
    }
    let available = detect_mica();
    MICA_AVAILABLE.store(u32::from(available), Ordering::Relaxed);
    available
}

/// 窗口应当使用的背景外观：能用 Mica 就用，否则保持不透明。
///
/// 关闭 Mica 时绝不能用 `Transparent` 代替——那会让内容后面的桌面直接透出来，
/// 文字失去底衬。只有 Mica 拿不到时才退回纯色。
pub fn window_background() -> WindowBackgroundAppearance {
    if mica_available() {
        WindowBackgroundAppearance::MicaBackdrop
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

/// 主窗口使用 Mica Alt：同一张壁纸，但着色更重，标题栏与内容层的材质更清楚。
///
/// 普通 Mica 在浅色下几乎是纯白，主窗口大面积留白时很难看出材质；Mica Alt
/// 会把壁纸颜色再压进底材一层，窗口仍保持安静，但不再是"一张白纸"。
pub fn window_background_alt() -> WindowBackgroundAppearance {
    if mica_available() {
        WindowBackgroundAppearance::MicaAltBackdrop
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

/// 当前是否真的在绘制 Mica。界面据此决定各层的不透明度。
pub fn mica_on() -> bool {
    mica_available()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn from_setting(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "暗色",
        }
    }

    pub fn is_dark(self, appearance: WindowAppearance) -> bool {
        match self {
            Self::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skin {
    Blue,
    Emerald,
    Violet,
    Amber,
    Rose,
    Slate,
}

impl Skin {
    pub const ALL: [Skin; 6] = [
        Skin::Blue,
        Skin::Emerald,
        Skin::Violet,
        Skin::Amber,
        Skin::Rose,
        Skin::Slate,
    ];

    pub fn from_setting(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "emerald" | "green" => Self::Emerald,
            "violet" | "purple" => Self::Violet,
            "amber" | "orange" => Self::Amber,
            "rose" | "pink" => Self::Rose,
            "slate" | "gray" => Self::Slate,
            _ => Self::Blue,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Emerald => "emerald",
            Self::Violet => "violet",
            Self::Amber => "amber",
            Self::Rose => "rose",
            Self::Slate => "slate",
        }
    }

    /// 该皮肤在当前明暗下的强调色六元组：
    /// `(accent, hover, active, soft, softer, on_accent)`。
    pub fn tokens(self, dark: bool) -> (u32, u32, u32, u32, u32, u32) {
        match (self, dark) {
            (Self::Blue, false) => (0x2F6FED, 0x2A63D8, 0x2456BE, 0xE6EDFC, 0xF3F7FE, 0xFFFFFF),
            (Self::Blue, true) => (0x88ADF5, 0xA3C0F7, 0x6F9CF3, 0x22304C, 0x20293C, 0x0A1430),
            (Self::Emerald, false) => (0x0F6E56, 0x0B5A45, 0x094A39, 0xE1F5EE, 0xECF8F2, 0xFFFFFF),
            (Self::Emerald, true) => (0x5DCAA5, 0x7BD9B8, 0x45B08C, 0x0B3B32, 0x0E2F27, 0x052E25),
            (Self::Violet, false) => (0x6D4AA6, 0x5A3C8C, 0x4A3075, 0xF0EAF9, 0xF5F1FC, 0xFFFFFF),
            (Self::Violet, true) => (0xC4A7F0, 0xD5BFF5, 0xA98BD8, 0x332A45, 0x2A2338, 0x1E1430),
            (Self::Amber, false) => (0xA35F00, 0x8A5000, 0x703F00, 0xFFF3E0, 0xFFF8EC, 0xFFFFFF),
            (Self::Amber, true) => (0xF2B45C, 0xF7C77D, 0xD99A3F, 0x453114, 0x3A2B12, 0x2B1A00),
            (Self::Rose, false) => (0xA32D5A, 0x8B244C, 0x731C3E, 0xFBEAF1, 0xFDF1F5, 0xFFFFFF),
            (Self::Rose, true) => (0xF0A0B8, 0xF5B8CB, 0xD987A1, 0x45222D, 0x3A1C26, 0x2D0E18),
            (Self::Slate, false) => (0x3F4A5A, 0x34404F, 0x2A3440, 0xEDF0F5, 0xF1F4F8, 0xFFFFFF),
            (Self::Slate, true) => (0xA8B8CC, 0xC0CDDD, 0x8FA2B9, 0x29313D, 0x252B34, 0x0D1420),
        }
    }

    /// 色板圆点用的颜色（按当前明暗取实际 accent，而不是浅色基色）。
    pub fn accent_hex(self, dark: bool) -> u32 {
        self.tokens(dark).0
    }

    pub fn label(self, language: crate::i18n::Language) -> &'static str {
        let zh = match self {
            Self::Blue => "默认蓝",
            Self::Emerald => "翡翠绿",
            Self::Violet => "紫罗兰",
            Self::Amber => "琥珀",
            Self::Rose => "玫瑰",
            Self::Slate => "石板灰",
        };
        crate::i18n::tr(language, zh)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    /// 卡片背景。
    pub card: Hsla,
    pub panel: Hsla,
    pub hover: Hsla,
    /// 按下/更强一档的悬停。工具栏图标按钮用它，淡的那档在纸面上会看不见。
    pub hover_strong: Hsla,
    pub line: Hsla,
    /// 输入框、可选卡片等需要更明显边界时使用。
    pub line_strong: Hsla,
    /// 导航、页签这类"我在哪"的选中底。中性墨洗，比 `hover_strong` 重一档。
    ///
    /// 选中块必须比悬停明显，否则鼠标停在相邻条目上时两块一样亮，
    /// 会读成"同时选中了两项"。
    pub selection: Hsla,
    /// 开关关态的轨道色。
    pub switch_off: Hsla,
    pub text: Hsla,
    pub sub: Hsla,
    /// 辅助说明文字（比 `sub` 更浅）。
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_active: Hsla,
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    /// 选中卡片、行悬停使用的极浅强调色。
    pub accent_softer: Hsla,
    pub ok: Hsla,
    pub ok_soft: Hsla,
    pub warn: Hsla,
    pub warn_soft: Hsla,
    pub bad: Hsla,
    pub bad_hover: Hsla,
    pub bad_soft: Hsla,
    pub bar: Hsla,
    pub overlay: Hsla,
    /// 对话框/大浮层的材质面：比纸面实，但仍留一点底色透上来。
    pub popup: Hsla,
    /// 对话框遮罩：只压 Mica 和褪色后的内容，不把窗口压成灰板。
    pub veil: Hsla,
    pub white: Hsla,
    pub dark: bool,

    /// Mica 下的窗口壳（标题栏、地址栏、侧栏留白）底色。半透，让材质透出来。
    pub frame: Hsla,
    /// Mica 下的纸面（列表、内容卡）底色。比 `frame` 实，保证文字可读。
    pub paper: Hsla,
    /// 菜单/下拉浮层底色。几乎不透明。
    pub surface_float: Hsla,
    /// 浮动内容的左右/底部边距。顶部贴标题栏，不留缝；
    /// Mica 只从两侧和窗口下沿露出来。
    pub paper_gap: f32,
}

pub fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn alpha(hex: u32, a: u8) -> Hsla {
    Hsla::from(Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: a as f32 / 255.0,
    })
}

impl Palette {
    pub fn light() -> Self {
        // Raw 层：ground / surface / overlay / ink / signal。
        // 语义层全部由 ink 加透明度派生——这样换主题或强调色时，线条和底纹自动跟着走，
        // 叠在材质上也不会像实色那样发脏。
        let ink = 0x1B1B1B;
        let mica = mica_on();
        Self {
            // 内容面的基准色。Mica 开启时它是半透的白，材质会从下面透出来。
            bg: if mica {
                alpha(0xFFFFFF, 184)
            } else {
                color(0xFBFBFB)
            },
            // 卡片是一张接近实白的内容面：Mica 只在标题栏和纸四周的缝里出现，
            // 卡内不再透壁纸色。半透明白叠在彩色壁纸上会把内容面染成灰绿，
            // 与参考稿的净白纸面差一截。
            card: if mica {
                alpha(0xFFFFFF, 250)
            } else {
                color(0xFFFFFF)
            },
            panel: if mica {
                alpha(0xFFFFFF, 120)
            } else {
                color(0xF7F7F7)
            },
            // 悬停/按下是"加白"而非加深：与材质同一方向，不会把材质压死。
            // 悬停是「加墨」而不是「加白」：纸面本身接近纯白，再加白等于没反应。
            // 4.5% / 8% 是能在纸面和白卡上都读出来、又不至于像选中态的两档。
            hover: alpha(0x1B1B1B, 12),
            hover_strong: alpha(0x1B1B1B, 21),
            line: alpha(ink, 26),
            line_strong: alpha(ink, 56),
            selection: alpha(0x1B1B1B, 28),
            switch_off: alpha(0x1B1B1B, 36),
            text: color(ink),
            sub: alpha(ink, 199),
            muted: alpha(ink, 161),
            accent: color(0x2F6FED),
            accent_hover: color(0x4A84F7),
            accent_active: color(0x2456BE),
            accent_text: color(0xFFFFFF),
            accent_soft: alpha(0x2F6FED, 31),
            accent_softer: alpha(0x2F6FED, 15),
            ok: color(0x107C10),
            ok_soft: alpha(0x107C10, 28),
            warn: color(0x875000),
            warn_soft: alpha(0x875000, 28),
            bad: color(0xC4314B),
            bad_hover: color(0xAA2740),
            bad_soft: alpha(0xC4314B, 26),
            // 工具栏/状态栏不再有独立底色，与窗口连成整体。
            bar: alpha(0xF3F3F3, 0),
            overlay: alpha(0x141414, 82),
            // 参考 dmrs：对话框面板留 7% 给材质，遮罩只压 30%，
            // 内容褪到 20% 后重影基本消失，窗口仍然像一块材质。
            popup: if mica {
                alpha(0xFFFFFF, 227)
            } else {
                color(0xFFFFFF)
            },
            veil: if mica {
                alpha(0x141414, 77)
            } else {
                alpha(0x141414, 82)
            },
            white: color(0xFFFFFF),
            dark: false,

            // Mica 三层：壳最透、纸面居中、浮层几乎不透明。
            // 壳层全透：Mica 是整窗底材，压任何底色都会把材质盖掉。
            // 文字可读性由纸面卡保证，不靠壳层。
            frame: if mica {
                alpha(0xF3F3F3, 0)
            } else {
                color(0xF3F3F3)
            },
            // 纸面是整窗的内容底：95% 白让壁纸色几乎不再参与混色，
            // 亮色下稳定落在 #FAFBFC 附近，和参考稿的内容纸一致。
            // 再透一档就会随壁纸明暗变成灰绿，设置页尤其明显。
            paper: if mica {
                alpha(0xFFFFFF, 244)
            } else {
                color(0xFBFBFB)
            },
            surface_float: if mica {
                alpha(0xFFFFFF, 240)
            } else {
                color(0xFFFFFF)
            },
            paper_gap: if mica { 4.0 } else { 0.0 },
        }
    }

    pub fn dark() -> Self {
        // 暗色不是把亮色反相：ground 压到近黑，纸面小幅提亮，
        // 描边从 ink 黑改成 ink 白——所以 alpha 用的是同一个 ink，只是 ink 本身是浅色。
        let ink = 0xCDD0D5;
        let mica = mica_on();
        Self {
            bg: if mica {
                alpha(0x1E1F22, 115)
            } else {
                color(0x18191B)
            },
            card: if mica {
                alpha(0xFFFFFF, 14)
            } else {
                color(0x1E1F22)
            },
            panel: if mica {
                alpha(0xFFFFFF, 10)
            } else {
                color(0x212226)
            },
            // 暗色下「加墨」会糊掉，改用提亮；两档同样留出层次。
            hover: alpha(0xFFFFFF, 16),
            hover_strong: alpha(0xFFFFFF, 28),
            line: alpha(ink, 20),
            line_strong: alpha(ink, 41),
            selection: alpha(0xCDD0D5, 33),
            switch_off: alpha(0xFFFFFF, 36),
            text: color(ink),
            sub: alpha(ink, 196),
            muted: alpha(ink, 148),
            // 暗色下强调色提亮降饱和，否则在深底上饱和度不足。
            accent: color(0x8FB4FF),
            accent_hover: color(0xA9C6FF),
            accent_active: color(0x6F9CF3),
            accent_text: color(0x0A1730),
            accent_soft: alpha(0x8FB4FF, 43),
            accent_softer: alpha(0x8FB4FF, 20),
            ok: color(0x6CCB5F),
            ok_soft: alpha(0x6CCB5F, 36),
            warn: color(0xE6B466),
            warn_soft: alpha(0xE6B466, 36),
            bad: color(0xF07A8C),
            bad_hover: color(0xE0657A),
            bad_soft: alpha(0xF07A8C, 36),
            bar: alpha(0x101012, 0),
            overlay: alpha(0x000000, 128),
            // 深色面板略亮一档，避免压暗后比周围更黑；遮罩 38%。
            popup: if mica {
                alpha(0x26282C, 217)
            } else {
                color(0x222326)
            },
            veil: if mica {
                alpha(0x000000, 97)
            } else {
                alpha(0x000000, 128)
            },
            white: color(0xFFFFFF),
            dark: true,

            // 暗色下 Mica 是深底，壳层也全透；层次交给纸面卡。
            frame: if mica {
                alpha(0x101012, 0)
            } else {
                color(0x101012)
            },
            paper: if mica {
                alpha(0x1E1F22, 200)
            } else {
                color(0x18191B)
            },
            surface_float: if mica {
                alpha(0x222326, 242)
            } else {
                color(0x222326)
            },
            paper_gap: if mica { 4.0 } else { 0.0 },
        }
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn for_skin(dark: bool, skin: Skin) -> Self {
        let mut palette = Self::from_dark(dark);
        let (accent, hover, active, soft, softer, text) = skin.tokens(dark);
        palette.accent = color(accent);
        palette.accent_hover = color(hover);
        palette.accent_active = color(active);
        palette.accent_soft = color(soft);
        palette.accent_softer = color(softer);
        palette.accent_text = color(text);
        palette
    }

    /// 用一支自定义基色覆盖强调色六元组。
    ///
    /// 只改强调色，不动纸面/文字/描边：自定义强调色不应该把整窗色调也拖走。
    /// 亮色按基色取 hover/active 的深一档，soft/softer 向白色混合；
    /// 暗色先把基色提亮到深底上可读的明度，再生成同族色阶。
    pub fn with_accent(mut self, accent: Option<u32>) -> Self {
        let Some(base) = accent else {
            return self;
        };
        if self.dark {
            let accent = mix_color(base, 0xFFFFFF, 0.45);
            self.accent = color(accent);
            self.accent_hover = color(mix_color(base, 0xFFFFFF, 0.55));
            self.accent_active = color(mix_color(base, 0xFFFFFF, 0.32));
            self.accent_soft = color(mix_color(base, 0x1E1F22, 0.86));
            self.accent_softer = color(mix_color(base, 0x1E1F22, 0.92));
            self.accent_text = if relative_luminance(accent) > 0.45 {
                color(0x101318)
            } else {
                color(0xFFFFFF)
            };
        } else {
            self.accent = color(base);
            self.accent_hover = color(scale_color(base, 0.92));
            self.accent_active = color(scale_color(base, 0.82));
            self.accent_soft = color(mix_color(base, 0xFFFFFF, 0.90));
            self.accent_softer = color(mix_color(base, 0xFFFFFF, 0.96));
            self.accent_text = if relative_luminance(base) > 0.55 {
                color(0x1B1B1B)
            } else {
                color(0xFFFFFF)
            };
        }
        self
    }
}

/// 解析 `#RRGGBB` / `RRGGBB`，返回 `0xRRGGBB`。
pub fn parse_hex_color(value: &str) -> Option<u32> {
    let text = value.trim().trim_start_matches('#');
    if text.len() != 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// 按通道线性混合：`t` 为 `b` 的权重（0 → a，1 → b）。
fn mix_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let av = ((a >> shift) & 0xFF) as f32;
        let bv = ((b >> shift) & 0xFF) as f32;
        ((av * (1.0 - t) + bv * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn scale_color(hex: u32, factor: f32) -> u32 {
    let channel = |shift: u32| {
        ((((hex >> shift) & 0xFF) as f32 * factor)
            .round()
            .clamp(0.0, 255.0) as u32)
            << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn relative_luminance(hex: u32) -> f32 {
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// 同步 GPUI Kit 语义主题，使 Input/Button/Switch 等内置控件与自绘界面一致。
pub fn apply(cx: &mut App, dark: bool, skin: Skin, accent: Option<u32>) {
    let palette = Palette::for_skin(dark, skin).with_accent(accent);
    Theme::change(
        if dark {
            ComponentThemeMode::Dark
        } else {
            ComponentThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        theme.font_family = ui_font_family().into();
        theme.mono_font_family = "Cascadia Mono".into();
        theme.font_size = px(ui_font_size());
        theme.mono_font_size = px((ui_font_size() - 0.5).max(9.0));
        theme.radius = px(RADIUS_MD);
        theme.radius_lg = px(RADIUS_LG);
        theme.focus_ring = true;

        theme.colors.background = palette.bg;
        theme.colors.foreground = palette.text;
        theme.colors.border = palette.line;
        theme.colors.input = palette.line_strong;
        theme.colors.accent = palette.accent_soft;
        theme.colors.accent_foreground = palette.accent;
        theme.colors.primary = palette.accent;
        theme.colors.primary_hover = palette.accent_hover;
        theme.colors.primary_active = palette.accent_active;
        theme.colors.primary_foreground = palette.accent_text;
        theme.colors.secondary = palette.panel;
        theme.colors.secondary_hover = palette.hover;
        theme.colors.secondary_active = palette.hover_strong;
        theme.colors.secondary_foreground = palette.text;
        // 按钮要有自己的底：`bar` 现在是全透明的窗口壳色，不能再当按钮底色用。
        theme.colors.button = palette.card;
        theme.colors.button_hover = palette.hover;
        theme.colors.button_active = palette.hover_strong;
        theme.colors.button_foreground = palette.text;
        theme.colors.button_primary = palette.accent;
        theme.colors.button_primary_hover = palette.accent_hover;
        theme.colors.button_primary_active = palette.accent_active;
        theme.colors.button_primary_foreground = palette.accent_text;
        theme.colors.button_secondary = palette.card;
        theme.colors.button_secondary_hover = palette.hover;
        theme.colors.button_secondary_active = palette.hover_strong;
        theme.colors.button_secondary_foreground = palette.text;
        theme.colors.muted = palette.hover;
        theme.colors.muted_foreground = palette.sub;
        theme.colors.caret = palette.accent;
        theme.colors.selection = palette.accent_soft;
        theme.colors.ring = palette.accent;
        theme.colors.list = palette.bg;
        theme.colors.list_hover = palette.hover;
        theme.colors.list_active = palette.accent_soft;
        theme.colors.list_active_border = palette.accent;
        theme.colors.list_head = palette.panel;
        theme.colors.list_even = palette.bg;
        theme.colors.table = palette.bg;
        theme.colors.table_even = palette.bg;
        theme.colors.table_hover = palette.accent_softer;
        theme.colors.table_active = palette.accent_soft;
        theme.colors.table_active_border = palette.accent;
        theme.colors.table_head = palette.panel;
        theme.colors.table_head_foreground = palette.muted;
        theme.colors.table_row_border = palette.line;
        theme.colors.tab = palette.panel;
        theme.colors.tab_active = palette.bg;
        theme.colors.tab_foreground = palette.sub;
        theme.colors.tab_active_foreground = palette.text;
        theme.colors.tab_bar = palette.bar;
        theme.colors.tab_bar_segmented = palette.panel;
        theme.colors.switch = palette.line_strong;
        theme.colors.switch_thumb = palette.white;
        theme.colors.progress_bar = palette.accent;
        theme.colors.slider_bar = palette.accent;
        theme.colors.slider_thumb = palette.accent;
        theme.colors.scrollbar = palette.bg;
        theme.colors.scrollbar_thumb = palette.line;
        theme.colors.scrollbar_thumb_hover = palette.muted;
        theme.colors.popover = palette.bg;
        theme.colors.popover_foreground = palette.text;
        theme.colors.danger = palette.bad;
        theme.colors.danger_hover = palette.bad;
        theme.colors.danger_active = palette.bad;
        theme.colors.danger_foreground = palette.white;
        theme.colors.warning = palette.warn;
        theme.colors.warning_hover = palette.warn;
        theme.colors.warning_active = palette.warn;
        theme.colors.warning_foreground = palette.white;
        theme.colors.success = palette.ok;
        theme.colors.success_hover = palette.ok;
        theme.colors.success_active = palette.ok;
        theme.colors.success_foreground = palette.white;
        theme.colors.overlay = palette.overlay;
        theme.colors.title_bar = palette.bar;
        theme.colors.title_bar_border = palette.line;
        theme.colors.status_bar = palette.bar;
        theme.colors.status_bar_border = palette.line;
        theme.colors.sidebar = palette.panel;
        theme.colors.sidebar_foreground = palette.text;
        theme.colors.sidebar_accent = palette.accent_soft;
        theme.colors.sidebar_accent_foreground = palette.accent;
        theme.colors.sidebar_border = palette.line;
        theme.colors.link = palette.accent;
        theme.colors.link_hover = palette.accent_hover;
        theme.colors.link_active = palette.accent_active;
    });
}
