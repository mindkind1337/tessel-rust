//! Explicit external open from the local project explorer.
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const SYSTEM_TYPES: &str = "mp4 m4v webm mov avi mkv wmv mpg mpeg 3gp ogv gif png jpg jpeg webp bmp ico svg tif tiff heic avif mp3 wav ogg oga flac m4a aac wma opus mid midi pdf docx xlsx pptx odt ods odp epub zip 7z rar tar gz tgz bz2 xz ttf otf woff woff2 psd";

fn system_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            SYSTEM_TYPES
                .split_ascii_whitespace()
                .any(|e| ext.eq_ignore_ascii_case(e))
        })
}

fn validate(path: &Path) -> Result<(), String> {
    let raw = path.to_str().ok_or("Invalid local file path.")?;
    if !path.is_absolute()
        || raw.encode_utf16().count() > 1024
        || raw
            .as_bytes()
            .get(..2)
            .is_some_and(|p| p.iter().all(|b| matches!(b, b'/' | b'\\')))
        || path.components().any(|c| match c {
            std::path::Component::Normal(n) => n.to_str().is_none_or(|s| {
                !crate::file_actions::name_ok(s)
                    || matches!(
                        s.split('.')
                            .next()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .as_str(),
                        "com0" | "lpt0" | "clock$"
                    )
            }),
            std::path::Component::ParentDir => true,
            _ => false,
        })
    {
        return Err("Invalid local file path.".into());
    }
    Ok(())
}

fn validate_file(path: &Path) -> Result<(), String> {
    validate(path)?;
    if crate::chat::citations::blocked_program(path) {
        return Err("This file type cannot be opened externally.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn code_command() -> Option<Command> {
    let search = std::env::var_os("PATH").unwrap_or_default();
    let bin = std::env::split_paths(&search)
        .filter(|p| p.is_absolute())
        .find(|p| p.join("code.cmd").is_file())?;
    let wrapper = bin.join("code.cmd");
    if wrapper.metadata().ok()?.len() > 64 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(wrapper).ok()?;
    let install = bin.parent()?.canonicalize().ok()?;
    // Read the installed CLI's versioned location; never execute wrapper text.
    let cli = text
        .split('"')
        .filter_map(|s| s.strip_prefix("%~dp0"))
        .find(|s| {
            s.to_ascii_lowercase()
                .ends_with(r"\resources\app\out\cli.js")
        })?;
    let cli = bin.join(cli).canonicalize().ok()?;
    let exe = install.join("Code.exe");
    if !cli.starts_with(&install) || !cli.is_file() || !exe.is_file() {
        return None;
    }
    let mut cmd = Command::new(exe);
    crate::agent_env::clean_command(&mut cmd);
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x08000000)
        .arg(cli)
        .env("ELECTRON_RUN_AS_NODE", "1")
        .env_remove("VSCODE_DEV");
    Some(cmd)
}

#[cfg(not(windows))]
fn code_command() -> Option<Command> {
    let search = std::env::var_os("PATH")?;
    let exe = std::env::split_paths(&search)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("code"))
        .find(|p| p.is_file())?;
    let mut cmd = Command::new(exe);
    crate::agent_env::clean_command(&mut cmd);
    Some(cmd)
}

fn goto_argument(path: &Path, position: Option<crate::files::FilePosition>) -> std::ffi::OsString {
    let mut arg = path.as_os_str().to_owned();
    if let Some(pos) = position {
        arg.push(format!(":{}:{}", pos.line, pos.column));
    }
    arg
}

fn open_in_code(path: &Path, position: Option<crate::files::FilePosition>) -> bool {
    let Some(mut cmd) = code_command() else {
        return false;
    };
    let Ok(mut child) = cmd
        .arg("-g")
        .arg(goto_argument(path, position))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(windows)]
fn system_open(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        core::{PCWSTR, w},
    };
    let path: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(path.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("The system could not open this file.".into())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn system_open(path: &Path) -> Result<(), String> {
    open::that_detached(path).map_err(|e| e.to_string())
}

pub(crate) fn open(
    root: &Path,
    file: &Path,
    position: Option<crate::files::FilePosition>,
) -> Result<Option<PathBuf>, String> {
    open_with(root, file, |p| open_in_code(p, position), system_open)
}

pub(crate) fn open_image(root: &Path, file: &Path) -> Result<(), String> {
    let supported = |path: &Path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| crate::raster_preview::supported(&ext.to_ascii_lowercase()))
    };
    let unavailable = "This image is no longer available.";
    if !supported(file) {
        return Err(unavailable.into());
    }
    match open_with(
        root,
        file,
        |_| false,
        |canonical| {
            if supported(canonical) {
                system_open(canonical)
            } else {
                Err(unavailable.into())
            }
        },
    )? {
        None => Ok(()),
        Some(_) => Err(unavailable.into()),
    }
}

pub(crate) fn under_project(root: &Path, file: &Path) -> bool {
    let file = dunce::simplified(file);
    file.starts_with(dunce::simplified(root))
        || root
            .canonicalize()
            .is_ok_and(|canonical| file.starts_with(dunce::simplified(&canonical)))
}

fn open_with(
    root: &Path,
    file: &Path,
    code: impl FnOnce(&Path) -> bool,
    system: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    let root = dunce::simplified(root);
    let file = dunce::simplified(file);
    validate(root)?;
    validate_file(file)?;
    if !under_project(root, file) {
        return Err("File is outside the project.".into());
    }
    let real = crate::files::confined(root, file)?;
    let real = dunce::simplified(&real);
    validate_file(real)?;
    if !real.is_file() {
        return Err("Select a regular file.".into());
    }
    if code(real) {
        return Ok(None);
    }
    if system_document(file) && system_document(real) {
        system(real)?;
        return Ok(None);
    }
    Ok(Some(real.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editor_external_goto_uses_the_open_draft_and_utf16_columns() {
        use crate::files::{Document, FilePosition, OutlineCursor};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("notes & records.txt");
        std::fs::write(&path, "saved version").unwrap();
        let mut doc = Document::open(root.path(), &path).unwrap();
        assert!(doc.external_available());
        assert_eq!(
            doc.external_position(),
            Some(FilePosition { line: 1, column: 1 })
        );
        doc.text = "intro\r\n😀éx".into();
        for cursor in [
            OutlineCursor::Chars(9),
            OutlineCursor::Bytes("intro\r\n😀é".len()),
        ] {
            doc.tools.outline_cursor = Some(cursor);
            assert_eq!(
                doc.external_position(),
                Some(FilePosition { line: 2, column: 4 })
            );
            assert_eq!(
                goto_argument(&path, doc.external_position()),
                format!("{}:2:4", path.display()).as_str()
            );
        }
        doc.preview_mode = true;
        assert!(doc.external_position().is_none());
        assert_eq!(goto_argument(&path, None), path.as_os_str());
        doc.deleted_on_disk = true;
        assert!(!doc.external_available());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved version");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires the installed VS Code CLI on PATH"]
    fn installed_code_cli_reports_version_without_opening_a_window() {
        let output = code_command()
            .expect("installed VS Code")
            .arg("--version")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| line.trim().starts_with("1."))
        );
    }

    #[test]
    #[cfg(windows)]
    fn editor_in_junction_project_accepts_its_canonical_file_only() {
        let temp = tempfile::tempdir().unwrap();
        let real = temp.path().join("project");
        let alias = temp.path().join("alias");
        std::fs::create_dir(&real).unwrap();
        let junction = Command::new("cmd")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&alias)
            .arg(&real)
            .output()
            .unwrap();
        assert!(junction.status.success());
        let path = real.join("document.txt");
        std::fs::write(&path, "fixture").unwrap();
        let doc = crate::files::Document::open(&alias, &alias.join("document.txt")).unwrap();
        assert!(doc.external_available());
        let canonical = dunce::canonicalize(&path).unwrap();
        assert!(
            open_with(&alias, &doc.path, |p| p == canonical, |_| panic!())
                .unwrap()
                .is_none()
        );
        let sibling = temp.path().join("outside.txt");
        std::fs::write(&sibling, "outside").unwrap();
        assert!(open_with(&alias, &sibling, |_| panic!(), |_| panic!()).is_err());
    }

    #[test]
    fn explorer_external_open_routes_originals_and_blocks_programs_before_launch() {
        let root = tempfile::tempdir().unwrap();
        for name in [
            "code & notes.js",
            "report.pdf",
            "test.cmd",
            "setup.EXE",
            "shortcut.lnk",
        ] {
            std::fs::write(root.path().join(name), b"fixture").unwrap();
        }
        let code = root.path().join("code & notes.js");
        let canonical_file = |p: &Path| dunce::canonicalize(p).unwrap();
        assert!(
            open_with(
                root.path(),
                &code,
                |p| p == canonical_file(&code),
                |_| panic!()
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(
            open_with(root.path(), &code, |_| false, |_| panic!())
                .unwrap()
                .unwrap(),
            canonical_file(&code)
        );
        let script = root.path().join("test.cmd");
        assert_eq!(
            open_with(root.path(), &script, |_| false, |_| panic!())
                .unwrap()
                .unwrap(),
            canonical_file(&script)
        );
        let pdf = root.path().join("report.pdf");
        assert!(
            open_with(
                root.path(),
                &pdf,
                |_| false,
                |p| {
                    assert_eq!(p, canonical_file(&pdf));
                    Ok(())
                }
            )
            .unwrap()
            .is_none()
        );
        for name in ["setup.EXE", "shortcut.lnk", "missing", "../outside.pdf"] {
            assert!(
                open_with(
                    root.path(),
                    &root.path().join(name),
                    |_| panic!(),
                    |_| panic!()
                )
                .is_err()
            );
        }
    }
}
