//! Windows 资源管理器压缩包缩略图处理器。
//!
//! 通过 `IThumbnailProvider` + `IInitializeWithFile` / `IInitializeWithStream`
//! 为 ZIP/7Z/RAR/CBZ/CBR 生成缩略图：复用引擎的归档识别与解包能力，取出第一张
//! 图片并用 `image` 解码、缩放，最后转换成 32bpp `HBITMAP` 返回给 Explorer。
//!
//! Explorer 对 `.zip` / `.7z` 这类带 ProgID 的文件通常用
//! `IInitializeWithStream` 初始化，对 `.cbz` 等普通文件可能用
//! `IInitializeWithFile`；两个接口都实现。流会先落到临时文件，再复用引擎的
//! 路径读取与分卷/伪装识别逻辑。
//!
//! 注册全部限定在 `HKCU\Software\Classes`。启用时会记录其他应用原有的
//! handler，停用/卸载时只在当前值仍是 RarkZip 的情况下恢复或删除。

#[cfg(windows)]
pub(crate) mod imp {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::path::{Path, PathBuf};

    use rarkzip_engine::{
        extract_archive_quiet, open_archive, ArchiveEntry, ArchiveInfo, ExtractMode,
        ExtractOptions, NoopSink, OpenOptions, Settings, ThumbnailSettings,
        DEFAULT_THUMBNAIL_FORMATS,
    };
    use windows::core::{implement, ComObject, Error, IUnknown, Interface, GUID, PCWSTR};
    use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
    use windows::Win32::Graphics::Gdi::{
        CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HBITMAP, HGDIOBJ,
    };
    use windows::Win32::System::Com::{
        IClassFactory, IClassFactory_Impl, IStream, STREAM_SEEK_SET,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IInitializeWithFile, IInitializeWithFile_Impl, IInitializeWithStream,
        IInitializeWithStream_Impl,
    };
    use windows::Win32::UI::Shell::{
        IThumbnailProvider, IThumbnailProvider_Impl, SHChangeNotify, StrCmpLogicalW,
        SHCNE_ASSOCCHANGED, SHCNF_IDLIST, WTSAT_ARGB, WTS_ALPHATYPE,
    };
    use winreg::enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS};
    use winreg::RegKey;

    /// `IThumbnailProvider` 的接口 IID，注册在 `.ext\ShellEx` 下。
    const THUMBNAIL_HANDLER_IID: &str = "{E357FCCD-A995-4576-B01F-234630154E96}";
    const CLSID_DESCRIPTION: &str = "RarkZip Archive Thumbnail";
    const BACKUP_KEY: &str = r"Software\RarkZip\ThumbnailHandler\Backup";

    /// 单张图片最大解压字节数，防止把超大文件读进 Explorer 进程。
    const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
    /// 为选图扫描的最大条目数，避免异常归档拖死 Explorer。
    const MAX_SCAN_ENTRIES: usize = 50_000;
    /// Explorer 请求的最大边长；解码侧另有尺寸/内存限制。
    const MAX_THUMBNAIL_EDGE: u32 = 2048;
    /// `IInitializeWithStream` 落到临时文件的最大字节数，避免异常来源写满磁盘。
    const MAX_STREAM_BYTES: u64 = 2 * 1024 * 1024 * 1024;

    /// 缩略图支持的扩展名；与设置默认值共用同一份清单。
    pub const THUMBNAIL_FORMATS: &[&str] = DEFAULT_THUMBNAIL_FORMATS;

    pub fn thumbnail_clsid() -> GUID {
        GUID::from_u128(0x6f1b4a56_3c7d_4e21_9a5b_2f8c1d4e6a70)
    }

    pub fn thumbnail_clsid_string() -> String {
        "{6F1B4A56-3C7D-4E21-9A5B-2F8C1D4E6A70}".to_string()
    }

    #[derive(Default)]
    struct ThumbnailState {
        path: Option<PathBuf>,
        stream: Option<IStream>,
    }

    #[implement(IThumbnailProvider, IInitializeWithFile, IInitializeWithStream)]
    struct ThumbnailProvider {
        state: RefCell<ThumbnailState>,
    }

    impl ThumbnailProvider {
        fn new() -> Self {
            Self {
                state: RefCell::new(ThumbnailState::default()),
            }
        }
    }

    impl IInitializeWithFile_Impl for ThumbnailProvider_Impl {
        fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> windows::core::Result<()> {
            let path = unsafe { pszfilepath.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
            if path.is_empty() {
                return Err(Error::from(E_INVALIDARG));
            }
            let mut state = self.state.borrow_mut();
            state.path = Some(PathBuf::from(path));
            state.stream = None;
            Ok(())
        }
    }

    impl IInitializeWithStream_Impl for ThumbnailProvider_Impl {
        fn Initialize(
            &self,
            pstream: windows::core::Ref<IStream>,
            _grfmode: u32,
        ) -> windows::core::Result<()> {
            let stream = pstream
                .as_ref()
                .ok_or_else(|| Error::from(E_INVALIDARG))?
                .clone();
            let mut state = self.state.borrow_mut();
            state.path = None;
            state.stream = Some(stream);
            Ok(())
        }
    }

    impl IThumbnailProvider_Impl for ThumbnailProvider_Impl {
        fn GetThumbnail(
            &self,
            cx: u32,
            phbmp: *mut HBITMAP,
            pdwalpha: *mut WTS_ALPHATYPE,
        ) -> windows::core::Result<()> {
            if phbmp.is_null() || pdwalpha.is_null() {
                return Err(Error::from(E_INVALIDARG));
            }
            unsafe {
                *phbmp = HBITMAP::default();
                *pdwalpha = WTSAT_ARGB;
            }
            let (path, stream) = {
                let state = self.state.borrow();
                (state.path.clone(), state.stream.clone())
            };
            if path.is_none() && stream.is_none() {
                return Err(Error::from(E_FAIL));
            }

            // 任何 panic 都不能穿过 COM 边界进入 Explorer。
            match catch_unwind(AssertUnwindSafe(|| {
                render_thumbnail(path.as_deref(), stream.as_ref(), cx)
            })) {
                Ok(Some(bitmap)) => {
                    unsafe {
                        *phbmp = bitmap;
                        *pdwalpha = WTSAT_ARGB;
                    }
                    Ok(())
                }
                _ => Err(Error::from(E_FAIL)),
            }
        }
    }

    #[implement(IClassFactory)]
    struct ThumbnailFactory;

    impl IClassFactory_Impl for ThumbnailFactory_Impl {
        fn CreateInstance(
            &self,
            _punkouter: windows::core::Ref<IUnknown>,
            riid: *const GUID,
            ppvobject: *mut *mut c_void,
        ) -> windows::core::Result<()> {
            if ppvobject.is_null() {
                return Err(Error::from(E_INVALIDARG));
            }
            let object: IUnknown = ComObject::new(ThumbnailProvider::new()).into_interface();
            unsafe { object.query(riid, ppvobject) }.ok()
        }

        fn LockServer(&self, _flock: windows::core::BOOL) -> windows::core::Result<()> {
            Ok(())
        }
    }

    pub(crate) fn thumbnail_factory() -> IClassFactory {
        ComObject::new(ThumbnailFactory).into_interface()
    }

    fn materialize_stream(stream: &IStream) -> Option<(tempfile::TempDir, PathBuf)> {
        use std::io::Write;

        let directory = tempfile::TempDir::new().ok()?;
        let path = directory.path().join("archive.bin");
        let mut file = std::fs::File::create(&path).ok()?;
        unsafe {
            let _ = stream.Seek(0, STREAM_SEEK_SET, None);
        }

        let mut buffer = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let mut read = 0u32;
            if unsafe {
                stream.Read(
                    buffer.as_mut_ptr() as *mut c_void,
                    buffer.len() as u32,
                    Some(&mut read),
                )
            }
            .is_err()
            {
                return None;
            }
            if read == 0 {
                break;
            }
            total += read as u64;
            if total > MAX_STREAM_BYTES {
                return None;
            }
            file.write_all(&buffer[..read as usize]).ok()?;
        }
        Some((directory, path))
    }

    fn render_thumbnail(path: Option<&Path>, stream: Option<&IStream>, cx: u32) -> Option<HBITMAP> {
        let materialized = if path.is_none() {
            stream.and_then(materialize_stream)
        } else {
            None
        };
        let path = path.or_else(|| materialized.as_ref().map(|(_, path)| path.as_path()))?;

        let settings = Settings::load();
        let info = open_archive(path, &OpenOptions::default()).ok()?;
        let index = pick_thumbnail_entry(&info, &settings.integration.thumbnail)?;
        let entry = info.entries.iter().find(|entry| entry.index == index)?;

        // 复用现有“选中单条解压”能力，支持分卷/apate/密码检测等全部引擎逻辑。
        let temp = tempfile::TempDir::new().ok()?;
        let options = ExtractOptions {
            mode: ExtractMode::Custom(temp.path().to_path_buf()),
            selected: Some(vec![index]),
            nested_depth: 0,
            propagate_motw: false,
            overwrite: true,
            ..Default::default()
        };
        extract_archive_quiet(path, &options, &NoopSink).ok()?;

        let relative = entry.path.replace('/', std::path::MAIN_SEPARATOR_STR);
        let extracted = temp.path().join(relative);
        if !extracted.is_file() {
            return None;
        }

        let image = decode_image(&extracted)?;
        let edge = cx.clamp(1, MAX_THUMBNAIL_EDGE);
        let thumbnail = image.thumbnail(edge, edge);
        create_hbitmap(&thumbnail)
    }

    fn decode_image(path: &Path) -> Option<image::DynamicImage> {
        let reader = image::ImageReader::open(rarkzip_engine::paths::to_extended(path)).ok()?;
        let mut reader = reader.with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16_384);
        limits.max_image_height = Some(16_384);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        reader.decode().ok()
    }

    fn create_hbitmap(image: &image::DynamicImage) -> Option<HBITMAP> {
        let rgba = image.to_rgba8();
        let width = rgba.width();
        let height = rgba.height();
        if width == 0 || height == 0 {
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap =
            unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
        if bits.is_null() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            return None;
        }

        let stride = width as usize * 4;
        let dst = bits as *mut u8;
        for (row, chunk) in rgba.as_raw().chunks_exact(stride).enumerate() {
            let row_ptr = unsafe { dst.add(row * stride) };
            for (column, pixel) in chunk.chunks_exact(4).enumerate() {
                let alpha = pixel[3] as u32;
                let red = (pixel[0] as u32 * alpha / 255) as u8;
                let green = (pixel[1] as u32 * alpha / 255) as u8;
                let blue = (pixel[2] as u32 * alpha / 255) as u8;
                let offset = column * 4;
                unsafe {
                    *row_ptr.add(offset) = blue;
                    *row_ptr.add(offset + 1) = green;
                    *row_ptr.add(offset + 2) = red;
                    *row_ptr.add(offset + 3) = alpha as u8;
                }
            }
        }
        Some(bitmap)
    }

    fn pick_thumbnail_entry(info: &ArchiveInfo, options: &ThumbnailSettings) -> Option<usize> {
        let mut best: Option<(usize, Vec<u16>)> = None;
        for entry in info.entries.iter().take(MAX_SCAN_ENTRIES) {
            if !is_thumbnail_candidate(entry, options) {
                continue;
            }
            let lower = entry.path.to_lowercase();
            if options.prefer_cover && lower.contains("cover") {
                return Some(entry.index);
            }
            if !options.natural_sort {
                return Some(entry.index);
            }
            let key = wide_key(&lower);
            let better = match &best {
                None => true,
                Some((_, best_key)) => unsafe {
                    StrCmpLogicalW(PCWSTR(key.as_ptr()), PCWSTR(best_key.as_ptr())) < 0
                },
            };
            if better {
                best = Some((entry.index, key));
            }
        }
        best.map(|(index, _)| index)
    }

    fn is_thumbnail_candidate(entry: &ArchiveEntry, options: &ThumbnailSettings) -> bool {
        if entry.is_dir || entry.is_symlink || entry.encrypted {
            return false;
        }
        if entry.size == 0 || entry.size > MAX_ENTRY_BYTES {
            return false;
        }

        let lower = entry.path.to_lowercase();
        if lower.contains("__macosx") {
            return false;
        }
        let name = lower.rsplit(['/', '\\']).next().unwrap_or(lower.as_str());
        if name.starts_with("._") {
            return false;
        }
        if options.skip_scanlation
            && ["credit", "note", "recruit", "invite", "logo"]
                .iter()
                .any(|term| lower.contains(term))
        {
            return false;
        }
        is_image_name(name)
    }

    fn is_image_name(name: &str) -> bool {
        let Some((_, extension)) = name.rsplit_once('.') else {
            return false;
        };
        matches!(
            extension,
            "jpg"
                | "jpeg"
                | "jpe"
                | "jfif"
                | "png"
                | "gif"
                | "webp"
                | "bmp"
                | "tif"
                | "tiff"
                | "ico"
        )
    }

    fn wide_key(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn normalize_extension(extension: &str) -> String {
        extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
    }

    fn is_our_clsid(value: &str) -> bool {
        value.trim().eq_ignore_ascii_case(&thumbnail_clsid_string())
    }

    fn handler_value(classes: &RegKey, path: &str) -> Option<String> {
        classes
            .open_subkey(path)
            .ok()?
            .get_value::<String, _>("")
            .ok()
    }

    fn notify_shell() {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }

    fn open_classes() -> anyhow::Result<RegKey> {
        Ok(RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Classes", KEY_ALL_ACCESS)?)
    }

    /// 只注册 COM 类，不接管任何扩展名（供 DllRegisterServer 使用）。
    pub(crate) fn register_thumbnail_clsid(dll: &Path) -> anyhow::Result<()> {
        let classes = open_classes()?;
        let (key, _) = classes.create_subkey(format!("CLSID\\{}", thumbnail_clsid_string()))?;
        key.set_value("", &CLSID_DESCRIPTION)?;
        let (inproc, _) = key.create_subkey("InprocServer32")?;
        inproc.set_value("", &dll.to_string_lossy().to_string())?;
        inproc.set_value("ThreadingModel", &"Apartment")?;
        Ok(())
    }

    pub fn register_thumbnail_handler(dll: &Path, formats: &[String]) -> anyhow::Result<()> {
        register_thumbnail_handler_inner(dll, formats, THUMBNAIL_FORMATS)
    }

    fn register_thumbnail_handler_inner(
        dll: &Path,
        formats: &[String],
        supported: &[&str],
    ) -> anyhow::Result<()> {
        if !dll.is_file() {
            anyhow::bail!("找不到缩略图处理器 DLL：{}", dll.display());
        }
        let selected: Vec<String> = formats
            .iter()
            .map(|format| normalize_extension(format))
            .filter(|format| supported.contains(&format.as_str()))
            .collect();
        if selected.is_empty() {
            anyhow::bail!("请至少选择一种缩略图格式");
        }

        register_thumbnail_clsid(dll)?;
        let classes = open_classes()?;
        let (backup, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(BACKUP_KEY)?;
        let clsid = thumbnail_clsid_string();

        for extension in supported {
            let extension = normalize_extension(extension);
            let path = format!(".{extension}\\ShellEx\\{THUMBNAIL_HANDLER_IID}");
            let current = handler_value(&classes, &path);
            if selected.iter().any(|item| item == &extension) {
                if current.as_deref().is_none_or(|value| !is_our_clsid(value)) {
                    match current.filter(|value| !value.trim().is_empty()) {
                        Some(previous) => {
                            let _ = backup.set_value(&extension, &previous);
                        }
                        None => {
                            // 当前没有其他 handler，清掉可能残留的旧备份，
                            // 停用时直接删除而不是恢复一个已不存在的值。
                            let _ = backup.delete_value(&extension);
                        }
                    }
                    let (key, _) = classes.create_subkey(&path)?;
                    key.set_value("", &clsid)?;
                }
            } else {
                restore_if_ours(&classes, Some(&backup), &path, &extension)?;
            }
        }

        notify_shell();
        Ok(())
    }

    fn restore_if_ours(
        classes: &RegKey,
        backup: Option<&RegKey>,
        path: &str,
        extension: &str,
    ) -> anyhow::Result<()> {
        if handler_value(classes, path)
            .as_deref()
            .is_some_and(is_our_clsid)
        {
            match backup.and_then(|backup| backup.get_value::<String, _>(extension).ok()) {
                Some(previous) if !previous.trim().is_empty() => {
                    let (key, _) = classes.create_subkey(path)?;
                    key.set_value("", &previous)?;
                }
                _ => {
                    let _ = classes.delete_subkey_all(path);
                }
            }
        }
        if let Some(backup) = backup {
            let _ = backup.delete_value(extension);
        }
        Ok(())
    }

    pub fn unregister_thumbnail_handler() -> anyhow::Result<()> {
        let Ok(classes) = open_classes() else {
            return Ok(());
        };
        let backup = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(BACKUP_KEY)
            .map(|(key, _)| key)
            .ok();

        for extension in THUMBNAIL_FORMATS {
            let extension = normalize_extension(extension);
            let path = format!(".{extension}\\ShellEx\\{THUMBNAIL_HANDLER_IID}");
            restore_if_ours(&classes, backup.as_ref(), &path, &extension)?;
        }

        let _ = classes.delete_subkey_all(format!("CLSID\\{}", thumbnail_clsid_string()));
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(BACKUP_KEY);
        notify_shell();
        Ok(())
    }

    pub fn thumbnail_handler_installed() -> bool {
        let Ok(classes) = open_classes() else {
            return false;
        };
        THUMBNAIL_FORMATS.iter().any(|extension| {
            let extension = normalize_extension(extension);
            let path = format!(".{extension}\\ShellEx\\{THUMBNAIL_HANDLER_IID}");
            handler_value(&classes, &path)
                .as_deref()
                .is_some_and(is_our_clsid)
        })
    }

    /// 供 `preview.rs` 的 `DllGetClassObject` 使用；其他 CLSID 继续返回
    /// `CLASS_E_CLASSNOTAVAILABLE`。
    pub(crate) fn class_object(
        rclsid: &GUID,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> Option<windows::core::HRESULT> {
        if *rclsid != thumbnail_clsid() {
            return None;
        }
        let factory = thumbnail_factory();
        Some(unsafe { factory.query(riid, ppv) })
    }

    #[cfg(all(windows, test))]
    mod tests {
        use super::*;
        use rarkzip_engine::ArchiveFormat;
        use std::io::Write;

        fn entry(index: usize, path: &str, size: u64) -> ArchiveEntry {
            ArchiveEntry {
                index,
                path: path.to_string(),
                is_dir: false,
                size,
                compressed_size: size,
                modified: None,
                method: "test".to_string(),
                encrypted: false,
                crc32: None,
                is_symlink: false,
                comment: None,
            }
        }

        fn archive(entries: Vec<ArchiveEntry>) -> ArchiveInfo {
            ArchiveInfo {
                path: PathBuf::from("test.zip"),
                payload_path: PathBuf::from("test.zip"),
                disguised: false,
                format: ArchiveFormat::Zip,
                entries,
                comment: None,
                encrypted: false,
                protected_container: false,
                payload_offset: 0,
                note: None,
            }
        }

        #[test]
        fn prefers_cover_when_enabled() {
            let info = archive(vec![
                entry(0, "001.jpg", 100),
                entry(1, "cover.jpg", 100),
                entry(2, "002.jpg", 100),
            ]);
            let options = ThumbnailSettings {
                prefer_cover: true,
                ..Default::default()
            };
            assert_eq!(pick_thumbnail_entry(&info, &options), Some(1));
        }

        #[test]
        fn natural_sort_puts_two_before_ten() {
            let info = archive(vec![
                entry(0, "10.jpg", 100),
                entry(1, "2.jpg", 100),
                entry(2, "1.jpg", 100),
            ]);
            let options = ThumbnailSettings {
                prefer_cover: false,
                natural_sort: true,
                ..Default::default()
            };
            assert_eq!(pick_thumbnail_entry(&info, &options), Some(2));
        }

        #[test]
        fn skips_macos_and_scanlation_files() {
            let info = archive(vec![
                entry(0, "__MACOSX/._cover.jpg", 100),
                entry(1, "._001.jpg", 100),
                entry(2, "credits.jpg", 100),
                entry(3, "001.jpg", 100),
            ]);
            let options = ThumbnailSettings {
                prefer_cover: true,
                skip_scanlation: true,
                ..Default::default()
            };
            assert_eq!(pick_thumbnail_entry(&info, &options), Some(3));
        }

        #[test]
        fn skips_encrypted_and_oversized_entries() {
            let mut encrypted = entry(0, "cover.jpg", 100);
            encrypted.encrypted = true;
            let info = archive(vec![
                encrypted,
                entry(1, "huge.jpg", MAX_ENTRY_BYTES + 1),
                entry(2, "small.jpg", 100),
            ]);
            assert_eq!(
                pick_thumbnail_entry(&info, &ThumbnailSettings::default()),
                Some(2)
            );
        }

        #[test]
        fn dll_get_class_object_creates_thumbnail_provider() {
            let mut ppv = std::ptr::null_mut();
            let hr = crate::preview::imp::DllGetClassObject(
                &thumbnail_clsid(),
                &IClassFactory::IID,
                &mut ppv,
            );
            assert!(hr.is_ok());
            assert!(!ppv.is_null());
            unsafe {
                let factory = IClassFactory::from_raw(ppv);
                let provider: IThumbnailProvider = factory.CreateInstance(None).unwrap();
                assert!(provider.cast::<IInitializeWithFile>().is_ok());
                drop(provider);
                drop(factory);
            }
        }

        #[test]
        fn provider_extracts_first_image_from_7z() {
            let temp = tempfile::tempdir().unwrap();
            let source = temp.path().join("001.png");
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 40, 40, 255]));
            image::DynamicImage::ImageRgba8(image)
                .write_to(
                    &mut std::fs::File::create(&source).unwrap(),
                    image::ImageFormat::Png,
                )
                .unwrap();

            let archive = temp.path().join("sample.7z");
            rarkzip_engine::create_archive(
                std::slice::from_ref(&source),
                &archive,
                &rarkzip_engine::CreateOptions {
                    format: ArchiveFormat::SevenZ,
                    overwrite: true,
                    ..Default::default()
                },
                &rarkzip_engine::NoopSink,
            )
            .unwrap();

            let factory = thumbnail_factory();
            let (bitmap, alpha) = unsafe {
                let provider: IThumbnailProvider = factory.CreateInstance(None).unwrap();
                let init: IInitializeWithFile = provider.cast().unwrap();
                let wide: Vec<u16> = archive
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                init.Initialize(PCWSTR(wide.as_ptr()), 0).unwrap();

                let mut bitmap = HBITMAP::default();
                let mut alpha = WTSAT_ARGB;
                provider.GetThumbnail(64, &mut bitmap, &mut alpha).unwrap();
                (bitmap, alpha)
            };
            assert!(!bitmap.is_invalid());
            assert_eq!(alpha.0, WTSAT_ARGB.0);
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
        }

        #[test]
        fn provider_accepts_stream_initialization() {
            use windows::Win32::UI::Shell::SHCreateMemStream;

            let temp = tempfile::tempdir().unwrap();
            let zip_path = temp.path().join("sample.zip");
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 160, 80, 255]));
            let mut png = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image)
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();

            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("010.png", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(png.get_ref()).unwrap();
            zip.finish().unwrap();

            let bytes = std::fs::read(&zip_path).unwrap();
            let stream = unsafe { SHCreateMemStream(Some(&bytes)) }.unwrap();
            let factory = thumbnail_factory();
            let (bitmap, alpha) = unsafe {
                let provider: IThumbnailProvider = factory.CreateInstance(None).unwrap();
                let init: IInitializeWithStream = provider.cast().unwrap();
                init.Initialize(&stream, 0).unwrap();

                let mut bitmap = HBITMAP::default();
                let mut alpha = WTSAT_ARGB;
                provider.GetThumbnail(64, &mut bitmap, &mut alpha).unwrap();
                (bitmap, alpha)
            };
            assert!(!bitmap.is_invalid());
            assert_eq!(alpha.0, WTSAT_ARGB.0);
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
        }

        #[test]
        fn provider_extracts_first_image_from_zip() {
            let temp = tempfile::tempdir().unwrap();
            let zip_path = temp.path().join("sample.zip");
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 40, 40, 255]));
            let mut png = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image)
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();

            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("001.png", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(png.get_ref()).unwrap();
            zip.finish().unwrap();

            let factory = thumbnail_factory();
            let (bitmap, alpha) = unsafe {
                let provider: IThumbnailProvider = factory.CreateInstance(None).unwrap();
                let init: IInitializeWithFile = provider.cast().unwrap();
                let wide: Vec<u16> = zip_path
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                init.Initialize(PCWSTR(wide.as_ptr()), 0).unwrap();

                let mut bitmap = HBITMAP::default();
                let mut alpha = WTSAT_ARGB;
                provider.GetThumbnail(64, &mut bitmap, &mut alpha).unwrap();
                (bitmap, alpha)
            };
            assert!(!bitmap.is_invalid());
            assert_eq!(alpha.0, WTSAT_ARGB.0);
            unsafe {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
        }

        #[test]
        #[ignore = "写入 HKCU\\Software\\Classes，需在 Windows 测试机上手动运行"]
        fn registration_restores_previous_handler() {
            let pid = std::process::id();
            let extension = format!("rarkzipthumbtest{pid}");
            let key_path = format!(".{extension}\\ShellEx\\{THUMBNAIL_HANDLER_IID}");
            let classes = open_classes().unwrap();
            let (key, _) = classes.create_subkey(&key_path).unwrap();
            key.set_value("", &"{00000000-0000-0000-0000-000000000001}")
                .unwrap();

            let dll = std::env::current_exe().unwrap();
            let result = std::panic::catch_unwind(|| {
                register_thumbnail_handler_inner(
                    &dll,
                    std::slice::from_ref(&extension),
                    &[extension.as_str()],
                )
                .unwrap();
                assert!(handler_value(&classes, &key_path)
                    .as_deref()
                    .is_some_and(is_our_clsid));
                unregister_thumbnail_handler_inner(&[extension.as_str()]).unwrap();
                assert_eq!(
                    handler_value(&classes, &key_path).as_deref(),
                    Some("{00000000-0000-0000-0000-000000000001}")
                );
            });
            let _ = classes.delete_subkey_all(&key_path);
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(BACKUP_KEY);
            result.unwrap();
        }

        fn unregister_thumbnail_handler_inner(supported: &[&str]) -> anyhow::Result<()> {
            let classes = open_classes()?;
            let backup = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(BACKUP_KEY)
                .map(|(key, _)| key)
                .ok();
            for extension in supported {
                let extension = normalize_extension(extension);
                let path = format!(".{extension}\\ShellEx\\{THUMBNAIL_HANDLER_IID}");
                restore_if_ours(&classes, backup.as_ref(), &path, &extension)?;
            }
            let _ = classes.delete_subkey_all(format!("CLSID\\{}", thumbnail_clsid_string()));
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(BACKUP_KEY);
            Ok(())
        }
    }
}

#[cfg(windows)]
pub use imp::{
    register_thumbnail_handler, thumbnail_clsid, thumbnail_clsid_string,
    thumbnail_handler_installed, unregister_thumbnail_handler, THUMBNAIL_FORMATS,
};
