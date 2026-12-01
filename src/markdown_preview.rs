use crate::preview::{Link, Preview};
use crate::rich_previews::{MarkdownSegment, extract_markdown_segments};
use eframe::egui;
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    sync::{Arc, OnceLock},
};

#[derive(Debug)]
pub enum Part {
    Text(Preview),
    Diagram(String),
}

#[derive(Default)]
struct Asset {
    decoded: OnceLock<Option<egui::ColorImage>>,
    gpu: OnceLock<Option<Arc<gpui::RenderImage>>>,
    texture: OnceLock<egui::TextureHandle>,
}

pub struct Markdown {
    pub source: Arc<String>,
    pub parts: Vec<Part>,
    assets: HashMap<String, Arc<Asset>>,
    changed: Arc<std::sync::atomic::AtomicBool>,
}

impl std::fmt::Debug for Markdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Markdown")
            .field("parts", &self.parts.len())
            .field("assets", &self.assets.len())
            .finish()
    }
}

impl Markdown {
    pub fn new(source: Arc<String>, local: Option<(&Path, &Path)>) -> Self {
        let parts: Vec<_> = extract_markdown_segments(&source)
            .into_iter()
            .map(|segment| match segment {
                MarkdownSegment::Prose(prose) => Part::Text(Preview::parse(&prose, true)),
                MarkdownSegment::Mermaid(diagram) => Part::Diagram(diagram),
            })
            .collect();
        let changed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut assets = HashMap::new();
        let mut queue = Vec::new();
        {
            for part in &parts {
                if let Part::Text(preview) = part {
                    for src in preview.image_sources() {
                        if (local.is_some() || src.starts_with("data:image/"))
                            && assets.len() < 256
                            && !assets.contains_key(src)
                        {
                            let asset = Arc::new(Asset::default());
                            queue.push((src.clone(), Arc::downgrade(&asset)));
                            assets.insert(src.clone(), asset);
                        }
                    }
                }
            }
            if !assets.is_empty() {
                let local = local.map(|(root, path)| (root.to_owned(), path.to_owned()));
                let updated = changed.clone();
                if std::thread::Builder::new()
                    .name("markdown-images".into())
                    .spawn(move || {
                        let mut available = 16 * 1024 * 1024;
                        for (src, weak) in queue {
                            let Some(asset) = weak.upgrade() else {
                                break;
                            };
                            let pixels = if available == 0 {
                                None
                            } else if src.starts_with("data:image/") {
                                embedded_image(&src)
                            } else {
                                local
                                    .as_ref()
                                    .and_then(|(root, path)| read_image(root, path, &src))
                            };
                            let pixels = pixels.filter(|p| p.pixels.len() <= available);
                            if let Some(p) = &pixels {
                                available -= p.pixels.len();
                            }
                            let _ = asset.decoded.set(pixels);
                            updated.store(true, std::sync::atomic::Ordering::Release);
                        }
                    })
                    .is_err()
                {
                    assets.clear();
                }
            }
        }
        Self {
            source,
            parts,
            assets,
            changed,
        }
    }

    pub fn take_changed(&self) -> bool {
        self.changed
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }

    pub fn gpui_image(&self, src: &str) -> Option<(Arc<gpui::RenderImage>, [usize; 2])> {
        let asset = self.assets.get(src)?;
        let pixels = asset.decoded.get()?.as_ref()?;
        let image = asset
            .gpu
            .get_or_init(|| crate::gpui_pixels::from_color_image(pixels))
            .clone()?;
        Some((image, pixels.size))
    }

    pub fn presented(&self) -> impl Iterator<Item = Arc<gpui::RenderImage>> + '_ {
        self.assets
            .keys()
            .filter_map(|src| self.gpui_image(src).map(|(pixels, _)| pixels))
    }

    pub fn show_image(&self, ui: &mut egui::Ui, src: &str, alt: &str) -> Option<egui::Response> {
        let asset = self.assets.get(src)?;
        let Some(decoded) = asset.decoded.get() else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
            return None;
        };
        let pixels = decoded.as_ref()?;
        let texture = asset.texture.get_or_init(|| {
            ui.ctx()
                .load_texture("markdown-image", pixels.clone(), Default::default())
        });
        Some(
            ui.add(
                egui::Image::new(texture)
                    .max_width(ui.available_width())
                    .sense(egui::Sense::click()),
            )
            .on_hover_text(alt),
        )
    }
}

pub(crate) fn embedded_image(src: &str) -> Option<eframe::egui::ColorImage> {
    let (ext, bytes) = embedded_image_bytes(src)?;
    crate::raster_preview::decode(ext, &bytes).ok()
}

pub(crate) fn embedded_image_bytes(src: &str) -> Option<(&str, Vec<u8>)> {
    use base64::Engine;
    let (header, data) = src.strip_prefix("data:image/")?.split_once(',')?;
    let mut fields = header.split(';');
    let ext = match fields.next()? {
        "svg+xml" => "svg",
        "x-icon" | "vnd.microsoft.icon" => "ico",
        ext if crate::raster_preview::supported(ext) => ext,
        _ => return None,
    };
    let bytes = percent_encoding::percent_decode_str(data).collect::<Vec<_>>();
    let bytes = if fields.any(|field| field.eq_ignore_ascii_case("base64")) {
        base64::engine::general_purpose::STANDARD
            .decode(bytes)
            .ok()?
    } else {
        bytes
    };
    Some((ext, bytes))
}

fn read_image(root: &Path, path: &Path, src: &str) -> Option<egui::ColorImage> {
    let value = src.trim();
    // Only document-relative image references can initiate a passive local read.
    let relative = value.replace('\\', "/");
    if relative.starts_with("//") || relative.contains(':') || relative.starts_with('#') {
        return None;
    }
    let decoded = percent_encoding::percent_decode_str(&relative)
        .decode_utf8()
        .ok()?;
    if decoded.contains(['\\', ':', '\0']) || decoded.starts_with("//") {
        return None;
    }
    let Link::File(target) = crate::preview::resolve(root, path, &relative).ok()? else {
        return None;
    };
    let ext = target.extension()?.to_str()?.to_ascii_lowercase();
    if !crate::raster_preview::supported(&ext) {
        return None;
    }
    let file = std::fs::File::open(&target).ok()?;
    #[cfg(windows)]
    if crate::files::opened_path(&file).as_ref() != Some(&target) {
        return None;
    }
    #[cfg(target_os = "linux")]
    if {
        use std::os::fd::AsRawFd;
        std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
            .ok()
            .as_ref()
            != Some(&target)
    } {
        return None;
    }
    let meta = file.metadata().ok()?;
    const MAX: u64 = 16 * 1024 * 1024;
    if !meta.is_file() || meta.len() > MAX {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX {
        return None;
    }
    crate::raster_preview::decode(&ext, &bytes).ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Document;

    #[test]
    fn markdown_embedded_image_uses_supplied_bytes() {
        let p = embedded_image("data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='2'%20height='1'%3E%3Crect%20width='2'%20height='1'%20fill='red'/%3E%3C/svg%3E").unwrap();
        assert_eq!(p.size, [2, 1]);
        assert_eq!(p.pixels[1].to_array(), [255, 0, 0, 255]);
        assert!(embedded_image("data:image/png;base64,not-a-png").is_none());
    }

    #[test]
    fn local_markdown_loads_inline_pixels_and_retains_link_and_draft_order() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("guide.md");
        let pixel = dir.path().join("sample image.png");
        image::RgbaImage::from_pixel(9, 7, image::Rgba([22, 60, 99, 255]))
            .save(pixel)
            .unwrap();
        let text = "Before [![sample](sample%20image.png)](notes.md) after\n\n~~~mermaid\nflowchart LR\n A --> B\n~~~";
        std::fs::write(&file, text).unwrap();
        let mut doc = Document::open(dir.path(), &file).unwrap();
        let md = doc.markdown();
        let [Part::Text(prose), Part::Diagram(_)] = md.parts.as_slice() else {
            panic!("expected prose then diagram");
        };
        assert_eq!(prose.plain(), "Before sample after");
        assert_eq!(prose.image_source(0, 1), Some("sample%20image.png"));
        assert_eq!(prose.blocks()[0].1[1].1.as_deref(), Some("notes.md"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let asset = &md.assets["sample%20image.png"];
        while asset.decoded.get().is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let decoded = asset.decoded.get().unwrap().as_ref().unwrap();
        assert_eq!(decoded.size, [9, 7]);
        assert_eq!(decoded.pixels[0].to_array(), [22, 60, 99, 255]);
        let ctx = egui::Context::default();
        let frame = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                prose.show_with_images(ui, |ui, src, alt| md.show_image(ui, src, alt));
            });
        });
        let id = asset.texture.get().unwrap().id();
        assert!(frame.textures_delta.set.iter().any(|(t, _)| *t == id));
        let mesh = ctx.tessellate(frame.shapes, frame.pixels_per_point);
        assert!(mesh.iter().any(
            |p| matches!(&p.primitive, egui::epaint::Primitive::Mesh(m) if m.texture_id == id)
        ));
        assert!(Arc::ptr_eq(&md, &doc.markdown()));
        doc.text = "New draft".into();
        assert!(doc.markdown().assets.is_empty());
        let mut virtual_doc = Document::from_readonly_text(
            dir.path().into(),
            file,
            "guest".into(),
            text.into(),
            true,
        );
        assert!(virtual_doc.markdown().assets.is_empty());
        for blocked in [
            "https://example.test/image.png",
            "//fileserver/share/image.png",
            "%5c%5cfileserver/share.png",
            "../outside.png",
            "file:///sample.png",
        ] {
            assert!(read_image(dir.path(), &dir.path().join("guide.md"), blocked).is_none());
        }
    }
}
