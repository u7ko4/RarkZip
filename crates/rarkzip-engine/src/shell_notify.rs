//! 通知 Windows 资源管理器刷新受创建/解压影响的文件与目录。
//!
//! Explorer 有时不会立即感知其他进程新建的文件；在操作成功后显式发送
//! `SHChangeNotify`，可以让已打开的文件夹及时显示新压缩包或解压产物。

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows::Win32::UI::Shell::{
        SHChangeNotify, SHCNE_CREATE, SHCNE_ID, SHCNE_UPDATEDIR, SHCNF_PATHW,
    };

    fn absolute(path: &Path) -> PathBuf {
        if path.is_absolute() {
            return path.to_path_buf();
        }
        std::env::current_dir()
            .map(|directory| directory.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }

    fn notify(event: SHCNE_ID, path: &Path) {
        if path.as_os_str().is_empty() {
            return;
        }
        let path = absolute(path);
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        unsafe {
            SHChangeNotify(
                event,
                SHCNF_PATHW,
                Some(wide.as_ptr() as *const c_void),
                None,
            );
        }
    }

    fn notify_parent(path: &Path) {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            notify(SHCNE_UPDATEDIR, parent);
        }
    }

    /// 新建文件/目录：刷新条目本身，并让父目录重新枚举。
    pub fn created(path: &Path) {
        let path = absolute(path);
        notify(SHCNE_CREATE, &path);
        notify_parent(&path);
    }

    /// 目录内容发生变化：刷新目录本身与父目录（新目录可能刚出现）。
    pub fn directory_updated(path: &Path) {
        let path = absolute(path);
        notify(SHCNE_UPDATEDIR, &path);
        notify_parent(&path);
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn created(_path: &Path) {}

    pub fn directory_updated(_path: &Path) {}
}

pub(crate) use imp::{created, directory_updated};
