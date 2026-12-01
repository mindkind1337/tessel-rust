use std::{
    io::Read,
    path::{Component, Path, PathBuf},
};

use crate::local_regular_file::open;
#[cfg(test)]
use std::fs::File;
const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub(super) fn path(value: &str, cwd: &Path) -> Option<PathBuf> {
    if value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
        return None;
    }
    let value = value.trim();
    let decoded;
    let value = if let Some(encoded) = value.strip_prefix("#orca-native-chat-file=") {
        for (i, byte) in encoded.bytes().enumerate() {
            if byte == b'%'
                && !encoded
                    .as_bytes()
                    .get(i + 1..i + 3)
                    .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
            {
                return None;
            }
        }
        decoded = percent_encoding::percent_decode_str(encoded)
            .decode_utf8()
            .ok()?;
        let literal = decoded.trim();
        if literal.is_empty() || literal.starts_with('#') || literal.chars().any(char::is_control) {
            return None;
        }
        literal
    } else if value.starts_with('#') {
        return None;
    } else {
        value
    };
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
        let input = Path::new(value);
        if input.is_absolute() {
            input.to_owned()
        } else {
            let relative = value.replace('\\', "/");
            if !cwd.is_absolute()
                || relative.starts_with('/')
                || relative.contains(':')
                || !matches!(
                    input.extension()?.to_str()?.to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "gif" | "webp"
                )
                || relative.split('/').any(|part| part == "..")
            {
                return None;
            }
            cwd.join(relative)
        }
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
            assert!(path(value, Path::new(".")).is_none(), "{value:?}");
        }
        #[cfg(windows)]
        for value in [
            r"C:\dir\NUL.gif",
            r"C:\dir\image.gif:stream",
            r"C:\dir\..\image.png",
        ] {
            assert!(path(value, Path::new(".")).is_none());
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
    fn relative_images_use_the_conversation_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let target = root.join("images").join("my picture.gif");
        for value in [
            "./images/my picture.gif",
            r"images\my picture.gif",
            "#orca-native-chat-file=images%2Fmy%20picture.gif",
        ] {
            assert_eq!(path(value, root).as_deref(), Some(target.as_path()));
        }
        for value in [
            "../outside.png",
            r"images\..\outside.png",
            "#orca-native-chat-file=..%2Foutside.png",
            "#fragment.gif",
            "#orca-native-chat-file=x%GG.gif",
            "https://example.invalid/x.png",
            "ssh://host/path.png",
            r"C:drive-relative.png",
            "notes.md",
        ] {
            assert!(path(value, root).is_none(), "{value}");
        }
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
