//! 多语言 UI 文案。中文/英文为手工维护的完整文案；其余 18 种语言由
//! `i18n_packs.rs` 提供核心导航的手工翻译与常用界面的机器翻译，未覆盖的键回退英文。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Zh,
    En,
    Ja,
    Ko,
    De,
    Fr,
    Es,
    Ru,
    Pt,
    It,
    Nl,
    Pl,
    Tr,
    Ar,
    Hi,
    Th,
    Vi,
    Id,
    Uk,
    Cs,
}

include!("i18n_packs.rs");

impl Language {
    pub const ALL: [Language; 20] = [
        Language::Zh,
        Language::En,
        Language::Ja,
        Language::Ko,
        Language::De,
        Language::Fr,
        Language::Es,
        Language::Ru,
        Language::Pt,
        Language::It,
        Language::Nl,
        Language::Pl,
        Language::Tr,
        Language::Ar,
        Language::Hi,
        Language::Th,
        Language::Vi,
        Language::Id,
        Language::Uk,
        Language::Cs,
    ];

    pub fn from_setting(value: &str) -> Self {
        let value = value.to_ascii_lowercase();
        if value.starts_with("zh") {
            return Self::Zh;
        }
        if value.starts_with("en") {
            return Self::En;
        }
        for language in Self::ALL.into_iter().skip(2) {
            if value == language.as_setting().to_ascii_lowercase() {
                return language;
            }
        }
        Self::Zh
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            Self::Zh => "zh-CN",
            Self::En => "en-US",
            Self::Ja => "ja-JP",
            Self::Ko => "ko-KR",
            Self::De => "de-DE",
            Self::Fr => "fr-FR",
            Self::Es => "es-ES",
            Self::Ru => "ru-RU",
            Self::Pt => "pt-BR",
            Self::It => "it-IT",
            Self::Nl => "nl-NL",
            Self::Pl => "pl-PL",
            Self::Tr => "tr-TR",
            Self::Ar => "ar-SA",
            Self::Hi => "hi-IN",
            Self::Th => "th-TH",
            Self::Vi => "vi-VN",
            Self::Id => "id-ID",
            Self::Uk => "uk-UA",
            Self::Cs => "cs-CZ",
        }
    }

    /// gpui-component 自带文案（输入框右键菜单等）使用的 locale 标签。
    /// 组件库只带 en / pt-BR / ru / zh-CN 等少量语言，其余语言回退英文。
    pub fn component_locale(self) -> &'static str {
        match self {
            Self::Zh => "zh-CN",
            Self::Pt => "pt-BR",
            Self::Ru => "ru",
            _ => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zh => "简体中文",
            Self::En => "English",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Es => "Español",
            Self::Ru => "Русский",
            Self::Pt => "Português",
            Self::It => "Italiano",
            Self::Nl => "Nederlands",
            Self::Pl => "Polski",
            Self::Tr => "Türkçe",
            Self::Ar => "العربية",
            Self::Hi => "हिन्दी",
            Self::Th => "ไทย",
            Self::Vi => "Tiếng Việt",
            Self::Id => "Bahasa Indonesia",
            Self::Uk => "Українська",
            Self::Cs => "Čeština",
        }
    }
}

pub fn tr(language: Language, zh: &'static str) -> &'static str {
    if language == Language::Zh {
        return zh;
    }
    if language == Language::En {
        return en(zh);
    }
    if let Some(pack) = pack(language) {
        if let Some((_, value)) = pack.iter().find(|(key, _)| *key == zh) {
            return value;
        }
    }
    en(zh)
}

/// Translate a template containing `{}` placeholders and fill it in order.
pub fn tr_fmt(language: Language, zh: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let template = tr(language, zh);
    let mut parts = template.split("{}");
    let mut output = String::new();
    if let Some(first) = parts.next() {
        output.push_str(first);
    }
    for (arg, part) in args.iter().zip(parts) {
        output.push_str(&arg.to_string());
        output.push_str(part);
    }
    output
}

fn en(zh: &'static str) -> &'static str {
    match zh {
        "文件" => "File",
        "窗口" => "Window",
        "编辑" => "Edit",
        "帮助" => "Help",
        "打开压缩包" => "Open Archive",
        "新建压缩包" | "新建压缩" => "New Archive",
        "选择文件，或直接拖入窗口" => "Choose a file, or drop it here",
        "添加文件并选择压缩格式" => "Add files and choose a compression format",
        "支持 ZIP · 7Z · RAR · TAR 等 50+ 格式" => {
            "Supports ZIP · 7Z · RAR · TAR and 50+ formats"
        }
        "快速打开" => "Quick open",
        "解压到指定文件夹…" => "Extract to Folder…",
        "测试完整性" => "Test Integrity",
        "扫描恶意软件" => "Scan for Malware",
        "计算哈希" => "Calculate Hash",
        "修复 ZIP 压缩包…" => "Repair ZIP…",
        "批量哈希…" => "Batch Hash…",
        "列设置…" => "Columns…",
        "工具栏按钮…" => "Toolbar Buttons…",
        "打开所在位置" => "Show in Folder",
        "关闭压缩包" => "Close Archive",
        "新建程序窗口" => "New Window",
        "关闭当前窗口" => "Close Window",
        "退出 RarkZip" => "Exit RarkZip",
        "任务中心" => "Task Center",
        "设置" => "Settings",
        "密码管理器" => "Password Manager",
        "密码恢复…" => "Password Recovery…",
        "切换浅色 / 暗色主题" => "Toggle Light / Dark Theme",
        "关于 RarkZip" => "About RarkZip",
        "添加文件…" => "Add Files…",
        "重命名…" => "Rename…",
        "删除选中条目" => "Delete Selected",
        "编辑注释…" => "Edit Comment…",
        "隐藏到系统托盘" => "Hide to Tray",
        "导入设置…" => "Import Settings…",
        "导出设置…" => "Export Settings…",
        "打开配置目录" => "Open Data Folder",
        "常规" => "General",
        "文件关联" => "File Associations",
        "右键菜单" => "Context Menu",
        "系统集成" => "System Integration",
        "解压" => "Extraction",
        "压缩" => "Compression",
        "外观" => "Appearance",
        "安全" => "Security",
        "高级" => "Advanced",
        "语言" => "Language",
        "名称" => "Name",
        "大小" => "Size",
        "压缩后" => "Compressed",
        "类型" => "Type",
        "修改时间" => "Modified",
        "方法" => "Method",
        "加密" => "Encrypted",
        "CRC" => "CRC",
        "属性" => "Attributes",
        "注释" => "Comment",
        "扩展" => "Extra",
        "完成" => "Done",
        "现代、快速、安全的压缩与归档管理" => "Modern, fast and secure archive management",
        "智能解压" => "Smart Extract",
        "最近打开" => "Recent Files",
        "最近打开文件" => "Recent Files",
        "记住最近打开文件" => "Remember recently opened files",
        "暂无最近打开的文件" => "No recently opened files",
        "清除最近记录" => "Clear Recent Files",
        "界面语言" => "Interface language",
        "切换后立即生效并保存；当前首批提供简体中文与 English。" => {
            "Changes apply immediately and are saved. 20 language packs are available."
        }
        "切换后立即生效并保存；已内置 20 种语言界面。" => {
            "Changes apply immediately and are saved. 20 language packs are built in."
        }
        "20 种语言包已内置；切换后菜单、设置导航与列表表头同步更新。" => {
            "20 language packs are built in; menus, settings navigation and column headers update with the language."
        }
        "语言包" => "Language packs",
        "主题皮肤" => "Theme skin",
        "检查更新" => "Check for Updates",
        "显示图像预览面板" => "Show image preview panel",
        "显示树形导航" => "Show folder tree",
        "显示注释面板" => "Show comment panel",
        "显示状态栏" => "Show status bar",
        "工具栏图标大小" => "Toolbar icon size",
        "工具栏高度" => "Toolbar height",
        "界面字号" => "UI font size",
        "跟随系统" => "System",
        "浅色" => "Light",
        "暗色" => "Dark",
        "最小化 / 关闭窗口时隐藏到系统托盘" => "Minimize / close window to system tray",
        "文件列表显示网格线" => "Show grid lines in file list",
        "整行选中" => "Full-row selection",
        "单击打开文件（否则双击）" => "Open files with a single click",
        "记录最近打开的压缩包" => "Remember recently opened archives",
        "Esc 关闭窗口" => "Esc closes the window",
        "工具栏合并到标题栏" => "Merge toolbar into title bar",
        "使用自定义标题栏" => "Use custom title bar",
        "主菜单" => "Main menu",
        "更多工具" => "More Tools",
        "未打开归档" => "No archive open",
        "图像预览" => "Image preview",
        "文本预览" => "Text preview",
        "文件较大，未生成文本预览" => "File is too large for text preview",
        "该文件不是可显示的文本" => "This file is not displayable text",
        "仅显示前部分内容" => "Only the beginning is shown",
        "空文件" => "Empty file",
        "{} 行" => "{} lines",
        "复制全文" => "Copy all",
        "查看文本" => "View text",
        "正在读取文本…" => "Reading text…",
        "文件较大，未打开文本查看器" => "File is too large for the text viewer",
        "选择文件以预览" => "Select a file to preview",
        "打开压缩包或新建压缩" => "Open an archive or create one",
        "双击进入 · F2 重命名 · Ctrl+E 解压" => {
            "Double-click to open · F2 rename · Ctrl+E extract"
        }
        "双击进入 · F2 重命名 · Ctrl+E 解压 · 图标视图下 Ctrl+滚轮 缩放" => {
            "Double-click to open · F2 rename · Ctrl+E extract · Ctrl+wheel zooms icon view"
        }
        "设置项与菜单将随语言切换；第三方语言包可按 JSON 结构扩展。" => {
            "Menus and settings switch with the selected language; third-party language packs can use the JSON structure."
        }
        "文件与文本加密" => "File & Text Encryption",
        "文件与文本加密…" => "File & Text Encryption…",
        "密码" => "Password",
        "确认密码" => "Confirm password",
        "算法" => "Algorithm",
        "显示密码" => "Show password",
        "本地加密，不联网" => "Local encryption, no network",
        "文本" => "Text",
        "隐写" => "Steganography",
        "输入或粘贴要加密的文本" => "Enter or paste text to encrypt",
        "输入或粘贴要解密的文本" => "Enter or paste text to decrypt",
        "就绪" => "Ready",
        "准备" => "Preparing",
        "正在压缩" => "Compressing",
        "校验" => "Verify",
        "正在解压" => "Extracting",
        "处理中" => "Processing",
        "处理中…" => "Processing…",
        "处理完成" => "Completed",
        "请输入密码" => "Enter a password",
        "两次输入的密码不一致" => "Passwords do not match",
        "开始处理文件" => "Starting files",
        "没有要加密的文本" => "No text to encrypt",
        "没有要解密的文本" => "No text to decrypt",
        "还没有待处理的文件" => "No files queued",
        "等待" => "Waiting",
        "失败" => "Failed",
        "移除" => "Remove",
        "自动" => "Auto",
        "始终" => "Always",
        "不压缩" => "Store",
        "与源文件相同" => "Same as source",
        "拖放文件或文件夹到这里" => "Drop files or folders here",
        "普通文件将加密为 .enc；兼容的 .enc 文件将解密" => {
            "Regular files are encrypted to .enc; compatible .enc files are decrypted"
        }
        "选择文件" => "Choose Files",
        "选择文件夹" => "Choose Folder",
        "待处理文件" => "Files",
        "清空" => "Clear",
        "压缩模式" => "Compression",
        "输出目录" => "Output folder",
        "选择目录…" => "Choose Folder…",
        "恢复默认" => "Use default",
        "开始处理" => "Start",
        "停止" => "Stop",
        "输出编码" => "Output encoding",
        "LZMA 压缩" => "LZMA compression",
        "每 N 个字符加空格" => "Space every N characters",
        "关闭" => "Off",
        "解密时自动识别编码、压缩与算法" => {
            "Encoding, compression and algorithm are detected automatically when decrypting"
        }
        "明文" => "Plaintext",
        "密文" => "Ciphertext",
        "复制" => "Copy",
        "已复制" => "Copied",
        "纯数字" => "Numbers",
        "选择或拖入载体图片" => "Choose or drop a carrier image",
        "支持 JPG / PNG / BMP；输出为 JPEG 隐写图" => {
            "Supports JPG / PNG / BMP; the output is a JPEG steganogram"
        }
        "载体图片" => "Carrier image",
        "选择图片…" => "Choose Image…",
        "隐写参数" => "Steganography settings",
        "JPEG 质量" => "JPEG quality",
        "最大边长" => "Max side",
        "原图" => "Original",
        "输出文件" => "Output file",
        "选择载体后自动生成" => "Generated after choosing a carrier",
        "要隐藏的文本" => "Text to hide",
        "与文本页共享" => "Shared with the Text tab",
        "制作隐写图" => "Create Steganogram",
        "从隐写图读取" => "Read from Steganogram",
        "隐写图已生成" => "Steganogram created",
        "已从隐写图读取文本" => "Text extracted from steganogram",
        "GnuPG 签名工具" => "GnuPG Signature Tool",
        "GnuPG 签名工具…" => "GnuPG Signature Tool…",
        "公钥" => "Public keys",
        "公钥已吊销" => "Key revoked",
        "公钥已过期" => "Key expired",
        "公钥无效" => "Invalid key",
        "公钥未通过自签名校验。" => "The public key failed its self-signature check.",
        "分离签名" => "Detached signature",
        "分离签名需要原始文件；明文签名可留空" => {
            "Detached signatures need the original file; clearsigned messages do not"
        }
        "分离签名需要选择被签名的原始文件" => {
            "Choose the signed file for this detached signature"
        }
        "密钥 ID" => "Key ID",
        "密钥创建" => "Key created",
        "密钥过期" => "Key expires",
        "导入公钥…" => "Import Key…",
        "导入签名者的公钥（.asc / .gpg）后即可离线校验。" => {
            "Import the signer's public key (.asc / .gpg) to verify offline."
        }
        "尚未导入公钥" => "No public keys imported",
        "尚未校验" => "Not verified yet",
        "已导入公钥" => "Public key imported",
        "已移除公钥" => "Public key removed",
        "打开目录" => "Open Folder",
        "指纹" => "Fingerprint",
        "支持 .sig / .asc / .gpg 与明文签名" => {
            "Supports .sig / .asc / .gpg and clearsigned messages"
        }
        "无法完成校验。" => "Verification could not be completed.",
        "明文签名" => "Clearsigned",
        "更换…" => "Change…",
        "未知签名者" => "Unknown signer",
        "本地公钥环" => "Local keyring",
        "本地公钥环中没有签发此签名的公钥，请先导入。" => {
            "The signing key is not in the local keyring. Import it first."
        }
        "校验失败" => "Verification failed",
        "校验完成" => "Verification complete",
        "校验签名" => "Verify Signature",
        "校验结果" => "Verification Result",
        "正在校验…" => "Verifying…",
        "清除" => "Clear",
        "移除公钥" => "Remove key",
        "签名与文件内容不匹配，文件可能已被修改。" => {
            "The signature does not match the file; the file may have been modified."
        }
        "签名与文件内容匹配，且公钥位于本地公钥环中。" => {
            "The signature matches the file, and the key is in the local keyring."
        }
        "签名与文本在同一文件中，无需原始文件" => {
            "The signature and text are in one file; no original file is needed"
        }
        "签名密钥已被吊销，不应信任。" => {
            "The signing key has been revoked and should not be trusted."
        }
        "签名已超过有效期。" => "The signature has expired.",
        "签名已过期" => "Signature expired",
        "签名文件" => "Signature file",
        "签名无效" => "Invalid signature",
        "签名时间" => "Signed at",
        "签名有效" => "Valid signature",
        "签名本身有效，但签名密钥已过期。" => {
            "The signature is valid, but the signing key has expired."
        }
        "签名者" => "Signer",
        "缺少公钥" => "Public key missing",
        "至" => "until",
        "被签名文件" => "Signed file",
        "详情" => "Details",
        "请选择签名文件" => "Choose a signature file",
        "请选择签名文件和原始文件" => "Choose both the signature and the original file",
        "选择或拖入原始文件" => "Choose or drop the original file",
        "选择或拖入签名文件" => "Choose or drop a signature file",
        "选择文件…" => "Choose File…",
        "选择签名…" => "Choose Signature…",
        "选择签名文件和被签名文件后开始校验" => {
            "Choose a signature and a signed file to start"
        }
        "签名" => "Sign",
        "私钥" => "Private keys",
        "签名私钥" => "Signing key",
        "导入私钥…" => "Import Key…",
        "尚未导入私钥" => "No private keys imported",
        "仅支持带口令的 OpenPGP 私钥。" => "Only passphrase-protected OpenPGP private keys are supported.",
        "选择或拖入要签名的文件" => "Choose or drop a file to sign",
        "支持任意文件类型" => "Supports any file type",
        "要签名的文件" => "File to sign",
        "签名选项" => "Signing options",
        "未选择私钥" => "No signing key selected",
        "选择文件后自动生成" => "Generated after choosing a file",
        "另存为…" => "Save As…",
        "ASCII armor (.asc)" => "ASCII armor (.asc)",
        "私钥口令" => "Private key passphrase",
        "显示口令" => "Show passphrase",
        "正在签名…" => "Signing…",
        "签名完成" => "Signing complete",
        "签名失败" => "Signing failed",
        "生成签名" => "Create Signature",
        "请选择文件、私钥和输出位置" => "Choose a file, signing key and output location",
        "请输入私钥口令" => "Enter the private key passphrase",
        "已吊销" => "Revoked",
        "移除私钥" => "Remove key",
        "签名结果" => "Signature Result",
        "ASCII armor" => "ASCII armor",
        "二进制签名" => "Binary signature",
        "尚未生成签名" => "No signature created yet",
        "选择文件、私钥并输入口令后生成签名" => {
            "Choose a file and signing key, then enter the passphrase to create a signature"
        }
        "签名已生成" => "Signature created",
        "签名文件已写入磁盘。" => "The signature file has been written to disk.",
        "格式" => "Format",
        "请选择要签名的文件" => "Choose a file to sign",
        "请选择签名输出文件" => "Choose where to save the signature",
        "请选择签名私钥" => "Choose a signing key",
        "已导入私钥" => "Private key imported",
        "已移除私钥" => "Private key removed",
        "原文件不会被修改，签名会写入单独的 .sig / .asc 文件。" => {
            "The original file is not modified; the signature is written to a separate .sig / .asc file."
        }
        "文件哈希" => "File Hash",
        "剪贴板正被其他程序占用，请稍后重试" => "The clipboard is in use by another program; try again later",
        "没有可复制的文件" => "No files to copy",
        "分配剪贴板内存失败：{}" => "Failed to allocate clipboard memory: {}",
        "锁定剪贴板内存失败" => "Failed to lock clipboard memory",
        "写入剪贴板失败：{}" => "Failed to write to the clipboard: {}",
        "当前平台不支持文件剪贴板" => "File clipboard is not supported on this platform",
        " · 按 {} 分卷" => " · Split by {}",
        "下载" => "Downloads",
        "文档" => "Documents",
        "桌面" => "Desktop",
        "打开压缩包或新建压缩包" => "Open an archive or create a new one",
        "压缩包名称包含不允许的字符" => "Archive name contains invalid characters",
        "正在取消…" => "Cancelling…",
        "已取消自动试密，等待手动输入" => "Automatic password test cancelled; waiting for manual input",
        "已取消自动尝试密码，请输入密码" => "Automatic password attempts cancelled; enter the password",
        "已清除最近打开记录" => "Recent files cleared",
        "解密" => "Decrypt",
        "RarkZip: 未获得管理员权限，操作已取消" => "RarkZip: administrator rights were not granted; the operation was cancelled",
        "RarkZip 解压失败" => "RarkZip Extraction Failed",
        "RarkZip 自解压" => "RarkZip Self-Extracting Archive",
        "将解压到：{}" => "Will extract to: {}",
        "解压完成：{}" => "Extraction complete: {}",
        "SFX 解压失败：{}" => "SFX extraction failed: {}",
        "RarkZip 自解压失败" => "RarkZip Self-Extraction Failed",
        "等待开始…" => "Waiting to start…",
        "解压中" => "Extracting",
        "压缩中" => "Compressing",
        "校验中" => "Verifying",
        "嵌套解压" => "Nested extraction",
        "安全扫描" => "Security scan",
        "RarkZip 设置" => "RarkZip Settings",
        "设置已导出：{}" => "Settings exported: {}",
        "导出设置失败：{}" => "Failed to export settings: {}",
        "设置已导入" => "Settings imported",
        "导入设置失败：{}" => "Failed to import settings: {}",
        "仅存储" => "Store only",
        "极快" => "Fastest",
        "很快" => "Very fast",
        "快" => "Fast",
        "较快" => "Faster",
        "标准" => "Standard",
        "较高" => "Better",
        "高" => "High",
        "很高" => "Very high",
        "极限" => "Maximum",
        "{}（自解压）" => "{} (self-extracting)",
        "不分卷" => "No split",
        "文本编码：{}" => "Text encoding: {}",
        "自动检测" => "Auto-detect",
        "简体中文" => "Simplified Chinese",
        "繁体中文" => "Traditional Chinese",
        "朝鲜语" => "Korean",
        "日语" => "Japanese",
        "西欧语言" => "Western European",
        "中欧语言" => "Central European",
        "西里尔语" => "Cyrillic",
        "土耳其语" => "Turkish",
        "希腊语" => "Greek",
        "阿拉伯语" => "Arabic",
        "希伯来语" => "Hebrew",
        "波罗的语" => "Baltic",
        "泰语" => "Thai",
        "未知" => "Unknown",
        "默认蓝" => "Blue",
        "翡翠绿" => "Emerald",
        "紫罗兰" => "Violet",
        "琥珀" => "Amber",
        "玫瑰" => "Rose",
        "石板灰" => "Slate",
        "强调色" => "Accent color",
        "选中行、开关、进度条与焦点边框使用的颜色" => {
            "Used for selected rows, switches, progress bars and focus borders"
        }
        "自定义颜色" => "Custom color",
        "已选择 {} 项 · 原始 {}（压缩后 {}）" => "{} selected · Original {} (compressed {})",
        "{} 个对象" => "{} objects",
        "原始 {} → 压缩后 {}（压缩率 {}）" => "Original {} → Compressed {} ({} saved)",
        "AES / 加密" => "AES / Encrypted",
        "列表" => "List",
        "向右滚动" => "Scroll Right",
        "向左滚动" => "Scroll Left",
        "图标" => "Icons",
        "图标大小" => "Icon size",
        "存储" => "Store",
        "导航" => "Navigation",
        "拖放文件到此处添加" => "Drop files here to add",
        "是" => "Yes",
        "目录" => "Directory",
        "符号链接" => "Symbolic link",
        "链接" => "Link",
        "预览" => "Preview",
        "解压 (Ctrl+E)" => "Extract (Ctrl+E)",
        "归档" => "Archive",
        "上级目录 (Backspace)" => "Parent folder (Backspace)",
        "新建压缩包 (Ctrl+N)" => "New Archive (Ctrl+N)",
        "打开压缩包 (Ctrl+O)" => "Open Archive (Ctrl+O)",
        "添加文件到压缩包" => "Add Files to Archive",
        "测试完整性 (Ctrl+T)" => "Test Integrity (Ctrl+T)",
        "AMSI 扫描恶意软件" => "AMSI Malware Scan",
        "文件哈希 (Ctrl+H)" => "File Hash (Ctrl+H)",
        "删除选中条目 (Del)" => "Delete Selected Entries (Del)",
        "设置 (F5)" => "Settings (F5)",
        "文本编码" => "Text Encoding",
        "切换浅色/暗色主题" => "Toggle Light/Dark Theme",
        "解压全部文件…" => "Extract All Files…",
        "解压选定的文件" => "Extract Selected Files",
        "解压全部文件到此处" => "Extract All Files Here",
        "打开" => "Open",
        "使用 RarkZip 打开" => "Open with RarkZip",
        "使用关联的程序打开" => "Open with Associated App",
        "删除文件" => "Delete Files",
        "重命名文件" => "Rename File",
        "全部选择" => "Select All",
        "转到上一级文件夹" => "Go to Parent Folder",
        "复制到剪贴板" => "Copy to Clipboard",
        "从剪贴板粘贴文件" => "Paste Files from Clipboard",
        "将完整路径复制到剪贴板中" => "Copy Full Path to Clipboard",
        "AMSI 不可用：{}" => "AMSI unavailable: {}",
        "AMSI 扫描完成：未检测到威胁（缓冲区 {} KB）" => "AMSI scan complete: no threats found (buffer {} KB)",
        "{} 个源 · {}" => "{} sources · {}",
        "保存注释失败：{}" => "Failed to save comment: {}",
        "修复失败：{}" => "Repair failed: {}",
        "修复完成：恢复 {}/{} 项 · 跳过 {} 项 → {}" => "Repair complete: recovered {}/{} items · skipped {} → {}",
        "删除失败：{}" => "Delete failed: {}",
        "压缩 {}" => "Compress {}",
        "复制前解压失败：{}" => "Failed to extract before copying: {}",
        "复制失败：{}" => "Copy failed: {}",
        "密码本试密失败：{}" => "Password-book test failed: {}",
        "密码正确，但写入密码本失败：{}" => "Password is correct, but saving it to the password book failed: {}",
        "已删除条目，重写 {} 项" => "Deleted entries; rewrote {} items",
        "已复制 {} 个条目到剪贴板" => "Copied {} entries to the clipboard",
        "已复制 {} 个条目的完整路径" => "Copied full paths for {} entries",
        "已找到密码并记入密码本：{}" => "Password found and saved to the password book: {}",
        "已添加 {} 个拖放条目" => "Added {} dropped entries",
        "已添加 {} 个拖放源文件" => "Added {} dropped source files",
        "已添加 {} 个条目" => "Added {} entries",
        "已粘贴 {} 个条目" => "Pasted {} entries",
        "扫描失败：{}" => "Scan failed: {}",
        "拖放添加失败：{}" => "Failed to add dropped items: {}",
        "新建文件夹失败：{}" => "Failed to create folder: {}",
        "未找到匹配密码（已尝试 {} 次）" => "No matching password found ({} attempts)",
        "校验 {}" => "Verify {}",
        "添加失败：{}" => "Add failed: {}",
        "确定从压缩包删除「{}」吗？" => "Delete “{}” from the archive?",
        "确定从压缩包删除选中的 {} 个条目吗？" => "Delete the {} selected entries from the archive?",
        "粘贴失败：{}" => "Paste failed: {}",
        "解压 {}" => "Extract {}",
        "读取剪贴板失败：{}" => "Failed to read the clipboard: {}",
        "进行中 {}%" => "In progress {}%",
        "重命名失败：{}" => "Rename failed: {}",
        "重新读取归档失败：{}" => "Failed to reload the archive: {}",
        "AMSI 检测到恶意内容，请勿解压或运行该文件" => "AMSI detected malicious content. Do not extract or run this file.",
        "SFX 暂不支持密码载荷" => "SFX does not support password-protected payloads yet",
        "ZIP 归档" => "ZIP archive",
        "任务在后台执行，不阻塞主窗口" => "Tasks run in the background without blocking the main window",
        "全部清除" => "Clear All",
        "剪贴板中没有文件" => "No files in the clipboard",
        "压缩任务已开始" => "Compression task started",
        "已在右侧预览面板打开" => "Opened in the preview panel on the right",
        "当前仅支持删除 ZIP 条目" => "Only ZIP entries can be deleted currently",
        "当前仅支持向 ZIP 归档拖放添加" => "Drag-and-drop adding is currently supported only for ZIP archives",
        "当前仅支持向 ZIP 归档添加文件" => "Adding files is currently supported only for ZIP archives",
        "当前仅支持向 ZIP 粘贴条目" => "Pasting entries is currently supported only for ZIP archives",
        "当前仅支持在 ZIP 中新建文件夹" => "Creating folders is currently supported only in ZIP archives",
        "当前仅支持编辑 ZIP 注释" => "Editing comments is currently supported only for ZIP archives",
        "当前仅支持重命名 ZIP 条目" => "Renaming entries is currently supported only for ZIP archives",
        "当前归档需要密码，请先输入密码后再复制" => "The current archive requires a password; enter it before copying",
        "拖入或双击压缩包后，任务会出现在这里" => "Tasks appear here after dropping or double-clicking an archive",
        "文件夹名称不能为空" => "Folder name cannot be empty",
        "文件夹已创建" => "Folder created",
        "条目已重命名" => "Entry renamed",
        "条目路径不能为空" => "Entry path cannot be empty",
        "注释已保存" => "Comment saved",
        "流式读取全部条目并校验 CRC" => "Stream all entries and verify CRCs",
        "移除记录" => "Remove Record",
        "试密中" => "Testing passwords",
        "请先导入字典文件" => "Import a dictionary file first",
        "请先打开压缩包" => "Open an archive first",
        "请先选择一个条目" => "Select an entry first",
        "请先选择要压缩的文件或文件夹" => "Choose files or folders to compress first",
        "请先选择要复制的条目" => "Select entries to copy first",
        "请先选择要恢复的压缩包" => "Choose an archive to recover first",
        "请输入压缩包名称" => "Enter an archive name",
        "请选择要修复的 ZIP 文件" => "Choose a ZIP file to repair",
        "运行中" => "Running",
        "选中条目没有可复制的文件" => "The selected entry has no files to copy",
        "重试" => "Retry",
        "重试失败项" => "Retry Failed Items",
        "新建压缩文件" => "New Archive",
        "密码恢复" => "Password Recovery",
        "文件夹" => "Folder",
        "已用系统程序打开：{}" => "Opened with the system app: {}",
        "打开文件失败：{}" => "Failed to open file: {}",
        "{} 项 · 原始 {}" => "{} items · Original {}",
        "打开失败：{}" => "Open failed: {}",
        "{} 个文件 · {} · 嵌套 {} 个" => "{} files · {} · {} nested",
        "解压完成：{} → {}" => "Extraction complete: {} → {}",
        "解压失败：{}" => "Extraction failed: {}",
        "已创建 {}" => "Created {}",
        "压缩失败：{}" => "Compression failed: {}",
        "{} · {} 项 · {}" => "{} · {} items · {}",
        "校验通过 · {} 项" => "Verification passed · {} items",
        "校验失败：{}" => "Verification failed: {}",
        "哈希完成：{}" => "Hash complete: {}",
        "哈希失败：{}" => "Hash failed: {}",
        "打开 {}" => "Open {}",
        "新建窗口失败：{}" => "Failed to create window: {}",
        "无法打开窗口：{}" => "Cannot open window: {}",
        "{} 个文件 · {} → {} ({})" => "{} files · {} → {} ({})",
        " · {} 卷" => " · {} volumes",
        "压缩包注释（可选）" => "Archive comment (optional)",
        "可选密码" => "Optional password",
        "在压缩包内查找…  Ctrl+F" => "Search in archive…  Ctrl+F",
        "备注（可选）" => "Notes (optional)",
        "尝试密码" => "Trying passwords",
        "归档名称" => "Archive name",
        "新条目路径" => "New entry path",
        "正在按密码本顺序自动尝试…" => "Trying passwords from the password book…",
        "输入新密码" => "Enter a new password",
        "任务已停止，未完成的输出文件已清理。" => "Task stopped; incomplete output files were removed.",
        "准备中" => "Preparing",
        "加密条目：解压时输入密码后可预览" => "Encrypted entry: enter the password during extraction to preview",
        "压缩包已创建" => "Archive created",
        "压缩失败" => "Compression failed",
        "压缩完成，可以打开查看内容。" => "Compression complete; you can open it to view the contents.",
        "密码错误，请重试" => "Incorrect password. Try again.",
        "已关闭压缩包" => "Archive closed",
        "已取消" => "Cancelled",
        "暂无注释" => "No comment",
        "此文件夹为空" => "This folder is empty",
        "没有匹配的条目" => "No matching entries",
        "等待输入" => "Waiting for input",
        "返回" => "Back",
        "需要密码" => "Password required",
        "预览功能初始化中…" => "Initializing preview…",
        "LZH 使用 LH5 压缩（级别 0 为仅存储）；不支持密码与注释。" => "LZH uses LH5 compression (level 0 stores only); passwords and comments are not supported.",
        "ISO 使用 Joliet 保留中文/长文件名；仅存储，不支持密码。" => "ISO uses Joliet to preserve Chinese/long filenames; stores only, passwords are not supported.",
        "ZPAQ 使用 JIDAC 归档（级别 0–5）；不支持密码与注释。" => "ZPAQ uses JIDAC archives (levels 0–5); passwords and comments are not supported.",
        "掩码：?l 小写  ?u 大写  ?d 数字  ?s 符号  ?a 全部  ?? 问号" => "Mask: ?l lowercase  ?u uppercase  ?d digits  ?s symbols  ?a all  ?? question mark",
        "文本密码本" => "Text password book",
        "字典/密码本" => "Dictionary / password book",
        "{}需要密码：{}" => "{} requires a password: {}",
        "{} 条密码" => "{} passwords",
        "· {} 条" => "· {} entries",
        "保存密码本失败：{}" => "Failed to save password book: {}",
        "密码本已导出：{}" => "Password book exported: {}",
        "导出失败：{}" => "Export failed: {}",
        "已导入 {} 条密码" => "Imported {} passwords",
        "已加载 {} 条候选密码" => "Loaded {} candidate passwords",
        "已尝试 {} / {}" => "Tried {} / {}",
        "当前 {} 个字符" => "{} characters",
        "读取字典失败：{}" => "Failed to read dictionary: {}",
        "· 按 {} 分卷" => " · Split by {}",
        "{}（压缩后约占 {}%）{}" => "{} (about {}% after compression){}",
        "7Z 使用 LZMA2 固实压缩；头加密随密码启用。" => "7Z uses LZMA2 solid compression; header encryption follows the password.",
        "AES-256 + 文件名加密（设置密码后启用）" => "AES-256 + filename encryption (enabled after setting a password)",
        "AES-256（设置密码后启用）" => "AES-256 (enabled after setting a password)",
        "AMSI 扫描" => "AMSI Scan",
        "CPU 线程数" => "CPU threads",
        "LZMA2 · 固实块" => "LZMA2 · Solid",
        "SFX 不支持分卷" => "SFX does not support volumes",
        "SFX 不支持密码；请清除密码或取消自解压" => "SFX does not support passwords; clear the password or disable SFX",
        "TAR 仅打包不压缩；修改时间与权限由引擎保留。" => "TAR packages without compression; the engine preserves timestamps and permissions.",
        "TAR.GZ 使用 gzip 单流压缩；不支持密码与注释。" => "TAR.GZ uses single-stream gzip; passwords and comments are not supported.",
        "Windows DPAPI 加密保存" => "Encrypted with Windows DPAPI",
        "ZIP · 自解压 EXE" => "ZIP · Self-extracting EXE",
        "ZIP 归档注释；留空表示清除注释" => "ZIP archive comment; leave empty to clear",
        "上移" => "Move Up",
        "下移" => "Move Down",
        "不分卷；超过所选大小时自动切分" => "No split; split automatically when the selected size is exceeded",
        "仅存储 0" => "Store only 0",
        "从字典文件逐行读取候选密码，速度快、命中率高" => "Read candidate passwords line by line from a dictionary; fast with a high hit rate",
        "位置" => "Location",
        "保存" => "Save",
        "全部显示" => "Show All",
        "兼容 ZIP 标准注释字段。" => "Compatible with the standard ZIP comment field.",
        "分卷大小" => "Volume size",
        "创建" => "Create",
        "创建自解压 EXE（SFX）" => "Create self-extracting EXE (SFX)",
        "删除" => "Delete",
        "删除、上移或下移后立即保存；自动试密严格按上表顺序执行。" => "Changes are saved immediately; automatic password attempts follow the table order.",
        "删除密码" => "Delete Password",
        "删除条目" => "Delete Entry",
        "加密算法" => "Encryption algorithm",
        "包含根文件夹" => "Include root folder",
        "压缩包名" => "Archive name",
        "压缩包注释" => "Archive comment",
        "压缩后删除源文件" => "Delete source files after compression",
        "压缩后测试" => "Test after compression",
        "压缩方法" => "Compression method",
        "压缩格式" => "Archive format",
        "压缩级别" => "Compression level",
        "原路径" => "Original path",
        "参数" => "Parameters",
        "取消" => "Cancel",
        "固定显示" => "Always shown",
        "在当前目录创建一个空文件夹条目。" => "Create an empty folder entry in the current directory.",
        "备注" => "Notes",
        "复制密码" => "Copy Password",
        "字典" => "Dictionary",
        "密码本为空" => "Password book is empty",
        "密码本为空，可先在密码本页面添加常用密码。" => "The password book is empty; add passwords on the Password Manager page first.",
        "密码本自动尝试失败后才会弹窗；手动输入成功后会自动记入密码本末尾。" => "The prompt appears only after automatic attempts fail; a successful manual entry is added to the end of the password book.",
        "密码（留空不加密）" => "Password (leave empty for no encryption)",
        "导入" => "Import",
        "导出" => "Export",
        "尚未导入字典文件" => "No dictionary imported",
        "尚未选择压缩包" => "No archive selected",
        "尚未选择文件或文件夹 · 拖放即可添加" => "No files or folders selected · drag and drop to add",
        "嵌套/首层压缩包需要密码；输入正确后继续当前解压任务。" => "The nested/outer archive requires a password; enter it to continue the current extraction.",
        "已启用 AES-256 内容加密 + 文件名加密" => "AES-256 content and filename encryption enabled",
        "已找到密码，并已追加到密码本" => "Password found and added to the password book",
        "已自动启用 AES-256" => "AES-256 enabled automatically",
        "开始压缩" => "Start Compression",
        "开始恢复" => "Start Recovery",
        "当前格式不支持密码；请选择 ZIP/ZIPX 或 7Z" => "This format does not support passwords; choose ZIP/ZIPX or 7Z",
        "当前格式为单文件流压缩，无附加高级选项。" => "This format is a single-stream compression format without advanced options.",
        "恢复" => "Recover",
        "恢复中…" => "Recovering…",
        "恢复只做快速试密，不会整包解压；找到的密码会写入密码本。" => "Recovery only tests passwords quickly without extracting the archive; a found password is saved to the password book.",
        "恢复模式" => "Recovery mode",
        "恢复目标" => "Recovery target",
        "打开归档" => "Open archive",
        "打开文件" => "Open file",
        "拖拽表头可调整列顺序；此处也可用 ↑/↓、显隐与宽度。" => "Drag headers to reorder columns; use ↑/↓, visibility and width here.",
        "按密码本顺序全部失败，请手动输入。" => "All password-book attempts failed; enter the password manually.",
        "按已知字符结构生成组合，如已知前缀或长度" => "Generate combinations from a known pattern, such as a prefix or length",
        "排除过滤器" => "Exclude filter",
        "掩码" => "Mask",
        "操作" => "Actions",
        "收起选项" => "Hide options",
        "文件夹名称" => "Folder name",
        "新密码" => "New password",
        "新建文件夹" => "New Folder",
        "新路径" => "New path",
        "暂停" => "Pause",
        "暴力" => "Brute force",
        "更多选项" => "More options",
        "更改" => "Change",
        "最短长度" => "Minimum length",
        "最长长度" => "Maximum length",
        "极限 9" => "Maximum 9",
        "根目录" => "Root directory",
        "模式" => "Mode",
        "正在恢复密码…" => "Recovering password…",
        "此操作无法撤销。" => "This cannot be undone.",
        "注释写入 ZIP 中央目录，可留空" => "The comment is stored in the ZIP central directory; can be empty",
        "添加" => "Add",
        "添加文件" => "Add Files",
        "添加文件夹" => "Add Folder",
        "点击密码即可直接尝试，无需再次点“解锁”。" => "Click a password to try it directly; no need to press Unlock again.",
        "确定从密码本删除这条密码吗？删除后自动试密将不再使用它。" => "Delete this password from the book? Automatic attempts will no longer use it.",
        "移除源文件" => "Remove source",
        "线程" => "Threads",
        "继续解压" => "Continue extraction",
        "编码" => "Encoding",
        "编辑注释" => "Edit Comment",
        "自动试密将按下方顺序执行；手动输入成功的密码会自动追加到末尾" => "Automatic attempts follow the order below; a successful manual entry is appended to the end",
        "自动（引擎默认）" => "Auto (engine default)",
        "自解压 EXE 只能输出单个文件" => "Self-extracting EXE can only output a single file",
        "解锁" => "Unlock",
        "该格式无法快速试密，请输入密码。" => "This format cannot be quickly tested; enter the password.",
        "路径使用 / 分隔；修改会重写 ZIP 归档。" => "Use / as the path separator; changes rewrite the ZIP archive.",
        "输入密码后继续当前解压任务。" => "Enter the password to continue the current extraction.",
        "输出为 .001、.002…，最后一卷可能更小" => "Output .001, .002…; the last volume may be smaller",
        "输出到" => "Output to",
        "选择压缩包…" => "Choose Archive…",
        "选择字典…" => "Choose Dictionary…",
        "选择显示列、调整列宽与顺序；设置会自动保存。" => "Choose visible columns, adjust widths and order; settings are saved automatically.",
        "选择源文件后显示预估" => "The estimate appears after choosing source files",
        "选择目标" => "Select target",
        "选择要显示的工具栏按钮；菜单与窗口控制固定保留。" => "Choose toolbar buttons; menus and window controls are always shown.",
        "遍历指定字符集的全部排列组合，耗时最长" => "Try every combination from the selected character set; slowest",
        "重命名条目" => "Rename Entry",
        "随压缩格式联动显示可用选项" => "Options follow the selected archive format",
        "隐藏不常用的按钮，保留核心工作流。" => "Hide less-used buttons while keeping the core workflow.",
        "预估结果" => "Estimated result",
        "高级设置" => "Advanced settings",
        "{} 个项目" => "{} items",
        "{} 个项目 → {}" => "{} items → {}",
        "{} 项" => "{} items",
        "{}% 正在压缩 {}" => "{}% Compressing {}",
        "{}% 正在解压 {}" => "{}% Extracting {}",
        "从密码本选择（{}）" => "Choose from password book ({})",
        "任务已取消。" => "Task cancelled.",
        "创建临时目录失败：{}" => "Failed to create temporary folder: {}",
        "创建目标目录失败：{}" => "Failed to create destination folder: {}",
        "压缩包" => "Archive",
        "压缩包中的文件 · {}" => "File in archive · {}",
        "压缩包所在位置" => "Archive location",
        "压缩完成" => "Compression complete",
        "压缩完成 · {}" => "Compression complete · {}",
        "压缩完成：{}" => "Compression complete: {}",
        "存在相同的文件" => "Same-name files exist",
        "密码 {}" => "Password {}",
        "密码本为空，可先在主窗口的密码本页面添加常用密码。" => "The password book is empty; add passwords on the Password Manager page first.",
        "密码错误，请重试。" => "Incorrect password. Try again.",
        "已暂停" => "Paused",
        "已用 {}" => "Elapsed {}",
        "已解压 {} 个文件 · {} → {}" => "Extracted {} files · {} → {}",
        "已解压 · {}" => "Extracted · {}",
        "常用位置" => "Common locations",
        "应用到全部文件(A)" => "Apply to all files (A)",
        "当前文件" => "Current file",
        "总计" => "Total",
        "提示：输入错误会停留在本窗口，可重新输入或取消。" => "Tip: an incorrect password keeps this window open; retry or cancel.",
        "操作未完成" => "Operation incomplete",
        "源文件" => "Source files",
        "点击密码即可直接尝试。" => "Click a password to try it directly.",
        "点击快速定位" => "Click for quick access",
        "现有文件" => "Existing file",
        "现有文件 · {}" => "Existing file · {}",
        "用时" => "Elapsed",
        "目标文件夹中已存在同名文件。" => "A file with the same name already exists in the destination folder.",
        "目标路径" => "Destination path",
        "确定" => "OK",
        "继续" => "Resume",
        "要解压的文件" => "File to extract",
        "覆盖" => "Overwrite",
        "覆盖(O)" => "Overwrite (O)",
        "解压到与压缩包同名的文件夹" => "Extract to a folder named after the archive",
        "解压后删除压缩文件" => "Delete the archive after extraction",
        "解压后打开目标文件夹" => "Open the destination folder after extraction",
        "解压完成" => "Extraction complete",
        "记住设置" => "Remember settings",
        "该压缩包已加密" => "This archive is encrypted",
        "请输入密码。" => "Enter the password.",
        "请选择解压目标路径。" => "Choose a destination path.",
        "跳过" => "Skip",
        "跳过(S)" => "Skip (S)",
        "跳过：只解压不冲突的文件；覆盖：用压缩包内文件替换；重命名：解压到新的目标文件夹。" => "Skip: extract only non-conflicting files; Overwrite: replace with archive contents; Rename: extract to a new destination folder.",
        "输入加密文件的密码。" => "Enter the password for the encrypted file.",
        "输入密码" => "Enter password",
        "输出位置" => "Output location",
        "选择以下选项：" => "Choose an option:",
        "选择解压目标位置。默认解压到与压缩包同名的文件夹。" => "Choose where to extract. The default is a folder named after the archive.",
        "选择解压路径" => "Choose extraction path",
        "重命名" => "Rename",
        "重命名(R)：{}" => "Rename (R): {}",
        "重命名解压文件失败：{}" => "Failed to rename extracted file: {}",
        "重复的文件" => "Duplicate files",
        "隐藏密码" => "Hide password",
        "驱动器 {}:" => "Drive {}:",
        "用 RarkZip 打开" => "Open with RarkZip",
        "在 RarkZip 主窗口中浏览压缩包内容" => "Browse the archive contents in the main RarkZip window",
        "智能解压到此" => "Smart extract here",
        "有独立根目录时直接解压，否则自动建同名文件夹" => "Extract directly when there is a single root folder; otherwise create a same-name folder",
        "解压到“压缩文件名”文件夹" => "Extract to a folder named after the archive",
        "在压缩包所在位置创建同名文件夹并解压" => "Create a same-name folder next to the archive and extract there",
        "智能解压到指定文件夹" => "Smart extract to a specified folder",
        "总是解压到下面指定的位置" => "Always extract to the location specified below",
        "解压到此处(&E)" => "Extract here (&E)",
        "解压到此处并删除" => "Extract here and delete",
        "智能解压到此处(&S)" => "Smart extract here (&S)",
        "智能解压到此处并删除" => "Smart extract here and delete",
        "解压到独立文件夹" => "Extract to a separate folder",
        "解压到独立文件夹并删除" => "Extract to a separate folder and delete",
        "解压到其他文件夹(&B)..." => "Extract to another folder (&B)…",
        "以管理员身份解压" => "Extract as administrator",
        "测试压缩文件" => "Test archive",
        "压缩文件预览..." => "Archive preview…",
        "压缩为“文件名.zip”" => "Compress to “filename.zip”",
        "压缩为“文件名.zip”并删除" => "Compress to “filename.zip” and delete",
        "压缩为“文件名.tar”" => "Compress to “filename.tar”",
        "压缩为“文件名.tgz”" => "Compress to “filename.tgz”",
        "压缩为“文件名.7z”" => "Compress to “filename.7z”",
        "压缩为“文件名.gz”" => "Compress to “filename.gz”",
        "压缩为“文件名.xz”" => "Compress to “filename.xz”",
        "压缩为“文件名.zst”" => "Compress to “filename.zst”",
        "压缩为独立的“文件名/文件夹名.zip”" => "Compress each to its own “filename/folder.zip”",
        "压缩为独立的“文件名/文件夹名.7z”" => "Compress each to its own “filename/folder.7z”",
        "新建压缩包…" => "New Archive…",
        "以管理员身份压缩" => "Compress as administrator",
        "在此处打开 RarkZip" => "Open RarkZip here",
        "在此处新建压缩包" => "Create a new archive here",
        "压缩包文件" => "Archive files",
        "UNIX 与流压缩" => "UNIX and stream compression",
        "软件包" => "Packages",
        "CD / DVD 镜像" => "CD / DVD images",
        "右键菜单已更新为当前版本" => "Context menu updated to the current version",
        "已移除 RarkZip 右键菜单" => "RarkZip context menu removed",
        "已注册 RarkZip 经典右键菜单" => "RarkZip classic context menu registered",
        "已卸载预览处理器" => "Preview handler uninstalled",
        "无法定位程序目录" => "Cannot locate the program folder",
        "已注册 RarkZip 预览处理器" => "RarkZip preview handler registered",
        "已禁用 RarkZip 右键菜单" => "RarkZip context menu disabled",
        "已重新注册 RarkZip 右键菜单" => "RarkZip context menu re-registered",
        "无法打开系统设置：{}" => "Failed to open system settings: {}",
        "更新右键菜单失败：{}" => "Failed to update the context menu: {}",
        "有 {} 个文件关联的双击动作更新失败" => "Failed to update the double-click action for {} file associations",
        "更新失败：{}" => "Update failed: {}",
        "卸载失败：{}" => "Uninstall failed: {}",
        "注册失败：{}" => "Registration failed: {}",
        "找不到预览处理器 DLL：{}" => "Preview handler DLL not found: {}",
        "注册预览处理器失败：{}" => "Failed to register the preview handler: {}",
        "操作失败：{}" => "Operation failed: {}",
        "{} 种" => "{} types",
        "{} 种格式已选" => "{} formats selected",
        "{} 种由其它程序接管" => "{} types handled by other apps",
        "已应用 {} 种格式的文件关联" => "Applied file associations for {} formats",
        "部分关联未应用（{} 项）：{}" => "Some associations were not applied ({} items): {}",
        "仅存储 (0)" => "Store only (0)",
        "最快压缩 (1-2)" => "Fastest (1-2)",
        "快速压缩 (3-4)" => "Fast (3-4)",
        "标准压缩 (5-6)" => "Standard (5-6)",
        "较好压缩 (7-8)" => "Better (7-8)",
        "极限压缩 (9)" => "Maximum (9)",
        "启动与列表行为，所有更改即时生效" => "Startup and list behavior; changes apply immediately",
        "决定双击压缩包时由 RarkZip 处理哪些格式；应用后这些格式的图标也按类型区分" => "Choose which formats RarkZip handles on double-click; applying also gives them type-specific icons",
        "管理 Windows 资源管理器右键菜单中 RarkZip 的入口与双击行为，更改即时生效" => "Manage RarkZip entries and double-click behavior in Explorer; changes apply immediately",
        "管理 Windows 资源管理器中的右键菜单、预览与缩略图集成，更改即时生效" => {
            "Manage the context menu, preview, and thumbnail integration in Windows Explorer; changes apply immediately"
        }
        "资源管理器右键菜单" => "Explorer context menu",
        "右键解压菜单" => "Context menu: Extract",
        "右键压缩菜单" => "Context menu: Compress",
        "菜单行为" => "Menu behavior",
        "右键菜单的整体行为" => "Overall context menu behavior",
        "预览与缩略图" => "Preview and thumbnails",
        "在资源管理器中预览压缩包内容，或用封面图片作为缩略图" => {
            "Preview archive contents in Explorer, or use a cover image as the thumbnail"
        }
        "预览与缩略图处理器需要 rarkzip_shell.dll 与 rarkzip.exe 放在同一目录。" => {
            "The preview and thumbnail handlers require rarkzip_shell.dll to be placed next to rarkzip.exe."
        }
        "控制解压行为与资源占用，所有更改即时生效" => "Control extraction behavior and resource usage; changes apply immediately",
        "默认格式、压缩级别与排除规则" => "Default format, compression level and exclude rules",
        "界面外观、布局与列表显示" => "Appearance, layout and list display",
        "解压安全策略与恶意内容扫描" => "Extraction safety and malicious content scanning",
        "临时目录、回收站与配置导入导出" => "Temporary files, recycle bin and configuration import/export",
        "界面语言与语言包" => "Interface language and language packs",
        "Aa 示例" => "Aa Sample",
        "Windows - 设置默认程序" => "Windows - Default Apps",
        "临时文件目录" => "Temporary folder",
        "传播 Mark-of-the-Web" => "Propagate Mark-of-the-Web",
        "使用 AMSI 扫描解压内容" => "Scan extracted content with AMSI",
        "关闭后使用系统标题栏；新窗口立即生效，当前窗口重启后生效" => "Use the system title bar when disabled; applies to new windows immediately and after restart for the current window",
        "关闭时使用双击打开，避免误触" => "Use double-click to open when off, preventing accidental opens",
        "其它" => "Other",
        "写入 HKCU，无需管理员权限；更改即时生效" => "Writes to HKCU; no administrator rights required, changes apply immediately",
        "减少磁盘碎片" => "Reduce disk fragmentation",
        "创建后逐条校验 CRC" => "Verify each entry's CRC after creation",
        "删除文件时移入回收站" => "Move deleted files to the Recycle Bin",
        "勾选后在压缩包的右键菜单中显示" => "Show in the archive context menu when checked",
        "勾选后在文件 / 文件夹的右键菜单中显示" => "Show in file/folder context menus when checked",
        "包含顶层文件夹" => "Include top-level folder",
        "单击打开文件" => "Open files with a single click",
        "卸载" => "Uninstall",
        "压缩完成后自动测试" => "Test the archive after compression",
        "压缩时保留所选目录本身" => "Keep the selected folder itself when compressing",
        "压缩菜单" => "Compression menu",
        "双击动作" => "Double-click action",
        "取消全选" => "Deselect All",
        "右键菜单已禁用；文件关联仍然保留" => "Context menu disabled; file associations are retained",
        "启用 Windows 长路径" => "Enable Windows long paths",
        "在任意文件类型上显示（含无扩展名）" => "Show for any file type (including files without an extension)",
        "在右侧显示选中图像的预览" => "Show a preview of the selected image on the right",
        "在开始页下拉菜单中显示最近打开的文件（最多 5 个）" => "Show recently opened files in the start page menu (up to 5)",
        "在条目之间绘制分隔线" => "Draw separators between entries",
        "在资源管理器中双击压缩包时执行的操作" => "Action performed when double-clicking an archive in Explorer",
        "在资源管理器空白处单击右键时显示" => "Show when right-clicking empty space in Explorer",
        "基础类型" => "Basic types",
        "多核同时处理多个压缩包" => "Process multiple archives in parallel across CPU cores",
        "密码本使用 Windows DPAPI 加密保存，仅当前用户可解密。" => "The password book is encrypted with Windows DPAPI and can only be decrypted by the current user.",
        "导入设置" => "Import settings",
        "导出备份或从文件恢复全部设置" => "Export a backup or restore all settings from a file",
        "导出设置" => "Export settings",
        "将网络来源标记写入解压后的文件" => "Write the Mark-of-the-Web to extracted files",
        "尚未选择目录" => "No folder selected",
        "层叠右键菜单" => "Cascading context menu",
        "嵌套展开深度" => "Nested expansion depth",
        "工具栏按钮" => "Toolbar buttons",
        "已注册" => "Registered",
        "已默认开启" => "Enabled by default",
        "并行解压" => "Parallel extraction",
        "扫描缓冲区" => "Scan buffer",
        "按下 Esc 直接关闭当前窗口" => "Press Esc to close the current window",
        "支持 ; 或 , 分隔多个规则；新建压缩时可逐次覆盖。" => "Separate multiple rules with ; or ,; each new archive can override them.",
        "支持超过 260 字符的深层目录" => "Support deep paths longer than 260 characters",
        "文件名代码页" => "Filename code page",
        "无独立根目录时自动建同名文件夹" => "Create a same-name folder when there is no single root folder",
        "显示左侧目录树导航" => "Show the folder tree navigation on the left",
        "显示底部状态栏" => "Show the bottom status bar",
        "显示归档注释面板" => "Show the archive comment panel",
        "更新菜单" => "Update menu",
        "未注册" => "Not registered",
        "注册右键菜单" => "Register context menu",
        "点「立即应用」后，所选格式的默认打开方式与文件图标一并换成 RarkZip；之后仍可在系统「默认应用」里改回去。" => "Applying switches the default handler and the file icon of the selected formats to RarkZip; you can still change it back in Windows Default Apps.",
        "所有用户…" => "All users…",
        "已请求管理员权限；确认后 zip / 7z / rar 等系统自带格式也会换成 RarkZip 的图标" => "Requesting administrator rights; once approved, system-owned formats such as zip / 7z / rar will also show RarkZip icons",
        "无法启动管理员进程" => "Could not start the elevated process",
        "RarkZip 文件关联" => "RarkZip file associations",
        "已为所有用户应用 {} 种格式的文件关联" => "Applied file associations for {} formats to all users",
        "浏览…" => "Browse…",
        "点击行内任意位置选中条目" => "Click anywhere in a row to select it",
        "禁用右键菜单" => "Disable context menu",
        "空白处右键菜单" => "Empty-space context menu",
        "立即应用" => "Apply immediately",
        "经典资源管理器菜单" => "Classic Explorer menu",
        "菜单的整体行为" => "Overall menu behavior",
        "解压内存上限" => "Extraction memory limit",
        "解压前预分配磁盘空间" => "Preallocate disk space before extraction",
        "解压后调用 Windows AMSI 检测恶意内容" => "Call Windows AMSI to detect malicious content after extraction",
        "解压时传播 Mark-of-the-Web（网络来源标记）" => "Propagate Mark-of-the-Web on extraction",
        "解压结果中的压缩包继续自动展开" => "Automatically expand archives found in extracted output",
        "解压菜单" => "Extraction menu",
        "设置文件" => "Settings file",
        "选择显示列、调整列宽与顺序" => "Choose visible columns, adjust widths and order",
        "递归展开嵌套压缩包" => "Recursively expand nested archives",
        "避免误删后无法恢复" => "Avoid permanent loss from accidental deletion",
        "配置与密码本目录" => "Configuration and password book folder",
        "重置" => "Reset",
        "隐藏 RarkZip 图标" => "Hide the RarkZip icon",
        "隐藏不常用的按钮，保留核心工作流" => "Hide less-used buttons while keeping the core workflow",
        "预览压缩文件" => "Preview archive",
        "预览处理器需要 rarkzip_shell.dll 与 rarkzip.exe 放在同一目录。" => "The preview handler requires rarkzip_shell.dll and rarkzip.exe in the same folder.",
        "默认压缩级别" => "Default compression level",
        "默认排除规则" => "Default exclusion rules",
        "默认格式" => "Default format",
        "已解压 {} 个文件" => "Extracted {} files",
        "粘贴期望的哈希值或校验和文件内容，自动匹配下方结果" => {
            "Paste expected hashes or checksum file contents; results are matched automatically"
        }
        "列设置" => "Column Settings",
        "文件哈希…" => "File Hash…",
        "哈希" => "Hash",
        "正在计算…" => "Calculating…",
        "尚未添加文件" => "No files added",
        "计算完成" => "Calculation complete",
        "个文件" => "files",
        "等待开始" => "Ready to start",
        "重新计算" => "Recalculate",
        "开始计算" => "Start",
        "匹配" => "Match",
        "不安全" => "Weak",
        "不匹配" => "Mismatch",
        "未校验" => "Unchecked",
        "错误" => "Errors",
        "已识别粘贴哈希" => "Pasted hash recognized",
        "已载入期望" => "Expected",
        "已载入期望哈希" => "Expected hashes loaded",
        "未设置" => "Not set",
        "列" => "Columns",
        "添加文件夹…" => "Add Folder…",
        "载入校验文件…" => "Load Checksum File…",
        "校验文件" => "Checksum file",
        "读取校验文件失败" => "Failed to read checksum file",
        "尚未添加文件 · 可添加多个文件或整个文件夹" => {
            "No files added · Add multiple files or a whole folder"
        }
        "也可以直接把文件拖到这里" => "You can also drag files here",
        "文件名" => "File name",
        "导出格式" => "Export format",
        "导出…" => "Export…",
        "没有可导出的哈希" => "No hashes to export",
        "校验文件已保存" => "Checksum file saved",
        "保存失败" => "Save failed",
        "复制全部" => "Copy All",
        "没有可复制的哈希" => "No hashes to copy",
        "哈希结果已复制" => "Hash results copied",
        "复制哈希值" => "Copy Hash",
        "已复制哈希值" => "Hash copied",
        "复制整行" => "Copy Row",
        "已复制整行" => "Row copied",
        "复制文件名" => "Copy File Name",
        "已复制文件名" => "File name copied",
        "已复制全部哈希" => "All hashes copied",
        "已添加到哈希列表" => "Added to hash list",
        "至少保留一个哈希算法" => "Keep at least one hash algorithm",
        "选中的算法将作为“文件哈希”窗口的列显示" => {
            "Selected algorithms appear as columns in the File Hash window."
        }
        "已选" => "Selected",
        "全选" => "Select All",
        "默认" => "Defaults",
        "哈希显示为大写字母" => "Show hashes in uppercase",
        "使用等宽字体显示哈希" => "Use a monospaced font for hashes",
        "显示" => "Display",
        "哈希窗口中的呈现方式" => "How hashes are displayed in the File Hash window",
        "哈希导出为大写字母" => "Export hashes in uppercase",
        "使用 Unix 换行符（LF）" => "Use Unix line endings (LF)",
        "使用空格加星号（*）分隔" => "Separate with a space and asterisk (*)",
        "校验和文件" => "Checksum files",
        "导出格式与文件内容行为" => "Export format and checksum file behavior",
        "打开文件哈希窗口后自动开始计算" => "Start hashing automatically on open",
        "在资源管理器中显示“计算文件哈希”" => {
            "Show “Calculate File Hash” in Explorer"
        }
        "行为" => "Behavior",
        "自动计算与资源管理器集成" => "Automatic hashing and Explorer integration",
        "资源管理器菜单对单个或多个文件均有效；选择多个文件时会打开一个哈希窗口并载入全部文件。文件夹不会显示该菜单。" => {
            "The Explorer menu works for one or multiple files; choosing multiple files opens one hash window with all files loaded. Folders do not show this menu."
        }
        "配置“计算文件哈希”的默认算法、显示方式与校验和导出" => {
            "Configure default algorithms, display and checksum export for Calculate File Hash."
        }
        "压缩包缩略图" => "Archive thumbnails",
        "在资源管理器中显示压缩包内的第一张图片" => {
            "Show the first image inside an archive as its Explorer thumbnail"
        }
        "启用压缩包缩略图" => "Enable archive thumbnails",
        "已启用压缩包缩略图" => "Archive thumbnails enabled",
        "已停用压缩包缩略图" => "Archive thumbnails disabled",
        "优先使用封面图片" => "Prefer images named “cover”",
        "跳过扫描组 / 宣传图" => "Skip scanlation / credit pages",
        "按自然顺序选择第一张图片" => "Choose the first image using natural sort",
        "请至少选择一种缩略图格式" => "Select at least one thumbnail format",
        "请至少保留一种缩略图格式" => "Keep at least one thumbnail format selected",
        "注册缩略图处理器失败：{}" => "Failed to register the thumbnail handler: {}",
        "停用缩略图处理器失败：{}" => "Failed to disable the thumbnail handler: {}",
        "更新缩略图设置失败：{}" => "Failed to update thumbnail settings: {}",
        "找不到缩略图处理器 DLL：{}" => "Thumbnail handler DLL not found: {}",
        "缩略图由 rarkzip_shell.dll 生成；加密压缩包暂不支持，失败时会显示系统图标。" => {
            "Thumbnails are generated by rarkzip_shell.dll; encrypted archives are not supported yet, and the system icon is shown on failure."
        }
        "预览处理器与缩略图处理器需要 rarkzip_shell.dll 与 rarkzip.exe 放在同一目录。" => {
            "The preview and thumbnail handlers require rarkzip_shell.dll to be placed next to rarkzip.exe."
        }
        "部分格式未能应用（{} 项）：{}" => {
            "Some formats could not be applied ({} items): {}"
        }
        "已选 {} · {} → {}" => "Selected {} · {} → {}",
        "加密设置" => "Encryption settings",
        "密码与算法只用于本次任务，数据不会离开本机" => {
            "Password and algorithm apply to this task only; data never leaves this device"
        }
        "普通文件加密为 .enc，兼容的 .enc 文件解密" => {
            "Regular files are encrypted to .enc; compatible .enc files are decrypted"
        }
        "也可以使用下方按钮选择" => "Or choose using the buttons below",
        "输出设置" => "Output settings",
        "加密文件的压缩方式与保存位置" => "Compression and destination for encrypted files",
        "自动按文件类型决定；始终压缩会明显变慢" => {
            "Auto picks by file type; Always compression is noticeably slower"
        }
        "编码与压缩" => "Encoding & compression",
        "左侧编辑明文，右侧查看密文或粘贴密文解密" => {
            "Edit plaintext on the left; view ciphertext or paste ciphertext to decrypt on the right"
        }
        "还没有选择载体图片" => "No carrier image selected yet",
        "选择 JPG / PNG / BMP 图片，文本会写进像素里" => {
            "Choose a JPG / PNG / BMP image; text is written into its pixels"
        }
        "隐写会改变像素；输出为 JPEG" => "Steganography alters pixels; output is JPEG",
        "质量越高越清晰，可隐藏的数据越少" => {
            "Higher quality looks sharper but hides less data"
        }
        "0 表示保留原图尺寸" => "0 keeps the original image size",
        "与文本页共享同一份明文" => "Shares the same plaintext as the Text tab",
        "仅支持带口令的 OpenPGP 私钥" => {
            "Only passphrase-protected OpenPGP private keys are supported"
        }
        "公钥可自由分发；校验只在本机完成" => {
            "Public keys can be shared freely; verification runs locally"
        }
        "分离签名需要；明文签名会忽略此项" => {
            "Required for detached signatures; ignored for clearsigned messages"
        }
        "分离签名（.sig）或明文签名（.asc）" => {
            "Detached signature (.sig) or clearsigned message (.asc)"
        }
        "原文件不会被修改，签名写入单独的 .sig / .asc 文件" => {
            "The original file is not modified; the signature is written to a separate .sig / .asc file"
        }
        "导入签名者的公钥（.asc / .gpg）后即可离线校验" => {
            "Import the signer's public key (.asc / .gpg) to verify offline"
        }
        "私钥与口令只用于本次签名" => {
            "Private key and passphrase are used for this signing task only"
        }
        "私钥只在本机读取，不会上传" => {
            "The private key is read locally and never uploaded"
        }
        "签名状态、签名者与指纹" => "Signature status, signer, and fingerprint",
        "签名者、指纹与输出位置" => "Signer, fingerprint, and output location",
        "基本" => "Basics",
        "压缩与解压" => "Compression & extraction",
        "外观与安全" => "Appearance & security",
        "其他" => "Other",
        _ => zh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_languages_are_available() {
        assert_eq!(Language::ALL.len(), 20);
        for language in Language::ALL {
            assert!(!language.label().is_empty());
            assert_eq!(Language::from_setting(language.as_setting()), language);
        }
    }

    #[test]
    fn every_translated_pack_is_complete() {
        for language in Language::ALL.into_iter().skip(2) {
            let pack = pack(language).expect("language pack");
            assert_eq!(pack.len(), 87, "{language:?}");
            assert!(pack
                .iter()
                .all(|(key, value)| !key.is_empty() && !value.is_empty()));
        }
    }

    #[test]
    fn core_strings_switch_per_language() {
        assert_eq!(tr(Language::Zh, "设置"), "设置");
        assert_eq!(tr(Language::En, "设置"), "Settings");
        assert_eq!(tr(Language::Ja, "设置"), "設定");
        assert_eq!(tr(Language::De, "文件"), "Datei");
        assert_eq!(tr(Language::Ar, "语言"), "اللغة");
        assert_eq!(tr(Language::Ja, "显示状态栏"), "ステータスバーを表示する");
        assert_eq!(
            tr(Language::Ja, "未打开归档"),
            "アーカイブが開かれていません"
        );
        assert_eq!(tr(Language::De, "密码管理器"), "Passwort-Manager");
        assert_eq!(tr(Language::Zh, "未收录"), "未收录");
    }

    #[test]
    fn format_templates_fill_arguments() {
        assert_eq!(
            tr_fmt(Language::Zh, "已解压 {} 个文件", &[&3]),
            "已解压 3 个文件"
        );
        assert_eq!(
            tr_fmt(Language::En, "已解压 {} 个文件", &[&3]),
            "Extracted 3 files"
        );
    }

    #[test]
    fn hash_feature_strings_are_translated() {
        for string in [
            "文件哈希",
            "文件哈希…",
            "正在计算…",
            "尚未添加文件",
            "计算完成",
            "匹配",
            "不匹配",
            "未校验",
            "校验文件",
            "导出格式",
            "复制全部",
            "导出…",
            "校验和文件",
            "行为",
            "哈希显示为大写字母",
        ] {
            assert_ne!(tr(Language::En, string), string, "{string}");
        }
    }

    #[test]
    fn thumbnail_strings_are_translated() {
        for string in [
            "系统集成",
            "压缩包缩略图",
            "预览与缩略图",
            "启用压缩包缩略图",
            "优先使用封面图片",
            "跳过扫描组 / 宣传图",
            "按自然顺序选择第一张图片",
            "请至少选择一种缩略图格式",
            "请至少保留一种缩略图格式",
            "右键解压菜单",
            "右键压缩菜单",
            "菜单行为",
        ] {
            assert_ne!(tr(Language::En, string), string, "{string}");
        }
    }
}
