//! Owner-initiated viewport captures for the browser annotation tray.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use webview2_com::{CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::Win32::{Foundation::HGLOBAL, System::Com::StructuredStorage::CreateStreamOnHGlobal};
use wry::WebViewExtWindows as _;

const MAX_ITEMS: usize = 20;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(4);
const RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug)]
pub(crate) struct Screenshot {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
pub(super) struct Tray {
    pub items: Vec<Screenshot>,
    pending: Option<(Instant, Receiver<Result<Screenshot, String>>)>,
}

impl Tray {
    pub fn available(&self) -> bool {
        self.pending.is_none()
    }

    pub fn capture(&mut self, view: &wry::WebView, folder: PathBuf) -> Result<(), String> {
        if self.items.len() >= MAX_ITEMS {
            return Err(
                "You can add up to 20 annotations. Remove one before capturing another page."
                    .into(),
            );
        }
        if !self.available() {
            return Err("A page capture is already in progress.".into());
        }
        let deadline = Instant::now() + TIMEOUT;
        let stream = unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }
            .map_err(|_| "Cannot allocate capture stream")?;
        let result_stream = stream.clone();
        let (tx, rx) = mpsc::channel();
        unsafe {
            view.webview().CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &CapturePreviewCompletedHandler::create(Box::new(move |status| {
                    let bytes = status
                        .map_err(|_| "Could not capture the page.".to_string())
                        .and_then(|_| {
                            if Instant::now() >= deadline {
                                return Err("Page capture timed out.".into());
                            }
                            super::capture::read_png(&result_stream, MAX_BYTES)
                        });
                    match bytes {
                        Ok(bytes) => {
                            std::thread::spawn(move || {
                                let _ = tx.send(save(&folder, &bytes));
                            });
                        }
                        Err(error) => {
                            let _ = tx.send(Err(error));
                        }
                    }
                    Ok(())
                })),
            )
        }
        .map_err(|_| "Could not start page capture.")?;
        self.pending = Some((deadline, rx));
        Ok(())
    }

    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let (deadline, rx) = self.pending.as_ref()?;
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) if Instant::now() < *deadline => return None,
            Err(_) => Err("Page capture did not complete.".into()),
        };
        self.pending = None;
        Some(result.map(|shot| self.items.push(shot)))
    }
}

fn save(folder: &Path, png: &[u8]) -> Result<Screenshot, String> {
    use image::ImageDecoder as _;
    let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(png))
        .map_err(|_| "Could not read captured PNG.")?;
    let (width, height) = decoder.dimensions();
    fs::create_dir_all(folder).map_err(|_| "Screenshot folder unavailable.")?;
    for entry in fs::read_dir(folder)
        .map_err(|_| "Screenshot folder unavailable.")?
        .flatten()
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name
            .strip_prefix("browser-")
            .and_then(|name| name.strip_suffix(".png"))
            .is_some_and(|id| id.len() == 12 && id.bytes().all(|c| c.is_ascii_alphanumeric()))
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= RETENTION)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    let mut out = tempfile::Builder::new()
        .prefix("browser-")
        .rand_bytes(12)
        .suffix(".png")
        .tempfile_in(folder)
        .map_err(|_| "Cannot create screenshot.")?;
    out.write_all(png)
        .and_then(|_| out.as_file().sync_all())
        .map_err(|_| "Cannot save screenshot.")?;
    let (_, path) = out.keep().map_err(|_| "Cannot keep screenshot.")?;
    Ok(Screenshot {
        path,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_capture_releases_the_tray_and_discards_late_replies() {
        let (tx, rx) = mpsc::channel();
        let mut tray = Tray {
            items: vec![],
            pending: Some((Instant::now(), rx)),
        };
        assert!(!tray.available());
        assert!(tray.poll().unwrap().is_err());
        assert!(tray.available());
        assert!(tx.send(Err("Late reply".into())).is_err());
        assert!(tray.items.is_empty());
    }

    #[test]
    fn capture_retention_removes_only_expired_owned_files() {
        let dir = tempfile::tempdir().unwrap();
        let old = std::time::SystemTime::now() - RETENTION - Duration::from_secs(2);
        for name in [
            "browser-123456789abc.png",
            "personal.png",
            "browser-123.png",
        ] {
            let file = fs::File::create(dir.path().join(name)).unwrap();
            file.set_modified(old).unwrap();
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(7, 3)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let a = save(dir.path(), png.get_ref()).unwrap();
        let b = save(dir.path(), png.get_ref()).unwrap();
        assert_ne!(a.path, b.path);
        assert_eq!((a.width, a.height), (7, 3));
        assert_eq!(fs::read(a.path).unwrap(), *png.get_ref());
        assert!(!dir.path().join("browser-123456789abc.png").exists());
        assert!(dir.path().join("personal.png").exists());
        assert!(dir.path().join("browser-123.png").exists());
    }
}
