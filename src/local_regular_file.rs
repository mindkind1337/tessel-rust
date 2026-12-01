//! Open an absolute local file without following symlinks or junctions.
#[cfg(windows)]
use std::path::PathBuf;
use std::{
    fs::File,
    path::{Component, Path},
};
pub(crate) fn open(path: &Path) -> Option<File> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    open_components(path)
}
#[cfg(windows)]
fn open_components(path: &Path) -> Option<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
    };
    let Component::Prefix(prefix) = path.components().next()? else {
        return None;
    };
    let std::path::Prefix::Disk(letter) = prefix.kind() else {
        return None;
    };
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    // Only removable, fixed, optical and RAM disks. A mapped drive may point to SMB.
    if !matches!(
        unsafe { GetDriveTypeW(windows::core::PCWSTR(root.as_ptr())) },
        2 | 3 | 5 | 6
    ) {
        return None;
    }
    // Pin each ancestor while opening its child, and examine each reparse point itself.
    let mut parents = Vec::new();
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if !matches!(component, Component::Normal(_)) {
            continue;
        }
        let last = current == path;
        let mut options = File::options();
        options
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
            .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).0);
        if last {
            options
                .read(true)
                .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0);
        } else {
            options.access_mode(FILE_READ_ATTRIBUTES.0);
        }
        let handle = options.open(&current).ok()?;
        let metadata = handle.metadata().ok()?;
        if crate::finder_model::has_reparse_point_attr(metadata.file_attributes()) {
            return None;
        }
        let actual = crate::files::opened_path(&handle)?;
        if !dunce::simplified(&actual)
            .to_str()?
            .eq_ignore_ascii_case(current.to_str()?)
        {
            return None;
        }
        if last {
            return metadata.is_file().then_some(handle);
        }
        if !metadata.is_dir() {
            return None;
        }
        parents.push(handle);
    }
    None
}

#[cfg(unix)]
fn open_components(path: &Path) -> Option<File> {
    use std::os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    };
    let mut parent = File::open("/").ok()?;
    let mut components = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n),
            _ => None,
        })
        .peekable();
    while let Some(name) = components.next() {
        let name = std::ffi::CString::new(name.as_bytes()).ok()?;
        let last = components.peek().is_none();
        let mut flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;
        if !last {
            flags |= libc::O_DIRECTORY;
        }
        // The parent handle anchors this component; O_NOFOLLOW applies to each one.
        let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
        if fd < 0 {
            return None;
        }
        parent = unsafe { File::from_raw_fd(fd) };
        if last {
            return parent.metadata().ok()?.is_file().then_some(parent);
        }
    }
    None
}
