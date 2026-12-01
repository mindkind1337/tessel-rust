use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub(super) fn path(value: &str) -> Option<PathBuf> {
    if value.is_empty() || value.len() > 4096 || value.contains('\0') {
        return None;
    }
    let path = if value
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
    {
        let url = url::Url::parse(value).ok()?;
        if url.host().is_some()
            || url.path().to_ascii_lowercase().contains("%2f")
            || url.path().to_ascii_lowercase().contains("%5c")
        {
            return None;
        }
        url.to_file_path().ok()?
    } else {
        PathBuf::from(value)
    };
    let spelling = path.to_str()?;
    if spelling.replace('\\', "/").starts_with("//")
        || spelling.contains('\0')
        || !path.is_absolute()
        || path.components().any(|c| c == Component::ParentDir)
    {
        return None;
    }
    #[cfg(windows)]
    {
        if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_))) || path.components().any(|c| matches!(c,Component::Normal(n) if !crate::file_actions::name_ok(n.to_str().unwrap_or("")))) {
            return None;
        }
    }
    Some(path)
}

#[cfg(windows)]
fn open(path: &Path) -> Option<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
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
            options.read(true);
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
fn open(path: &Path) -> Option<File> {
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

pub(super) fn read(path: &Path) -> Option<String> {
    use base64::Engine;
    let file = open(path)?;
    if file.metadata().ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let mime = match image::guess_format(&bytes).ok()? {
        image::ImageFormat::Gif => "image/gif",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::WebP => "image/webp",
        _ => return None,
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_gallery_rejects_network_devices_invalid_and_oversize_files() {
        for value in [
            r"\\example.invalid\share\p.png",
            "//example.invalid/share/p.png",
            r"\\?\C:\img.png",
            r"\\.\pipe\name",
            "relative.png",
            "file://example.invalid/path",
            "file:///some%2Fpath",
            "bad\0name",
        ] {
            assert!(path(value).is_none(), "{value:?}");
        }
        #[cfg(windows)]
        for value in [
            r"C:\dir\NUL.gif",
            r"C:\dir\image.gif:stream",
            r"C:\dir\..\image.png",
        ] {
            assert!(path(value).is_none());
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(read(dir.path()).is_none());
        let file = dir.path().join("oversized.png");
        let oversized = File::create(&file).unwrap();
        oversized.set_len(MAX_BYTES + 1).unwrap();
        drop(oversized);
        assert!(read(&file).is_none());
        std::fs::write(&file, b"not an image").unwrap();
        assert!(read(&file).is_none());
    }
    #[test]
    fn local_gallery_refuses_linked_parent() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        let alias = dir.path().join("alias");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("test.gif"), b"GIF89afake").unwrap();
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(&alias)
                .arg(&real)
                .output()
                .unwrap()
                .status
                .success()
        );
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        assert!(open(&real.join("test.gif")).is_some());
        assert!(open(&alias.join("test.gif")).is_none());
    }
}
