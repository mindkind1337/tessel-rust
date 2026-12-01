use eframe::egui;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub id: u64,
    pub label: String,
    pub available: bool,
    pub thumbnail: Option<Arc<Pixels>>,
}

struct Image {
    thumbnail_scheduled: bool,
    chip: Chip,
    data: Option<Arc<str>>,
}

pub struct Pixels {
    pub id: u64,
    pub size: [usize; 2],
    decoded: egui::ColorImage,
    native: OnceLock<Option<Arc<gpui::RenderImage>>>,
    texture: OnceLock<egui::TextureHandle>,
}
impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pixels")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish()
    }
}
impl PartialEq for Pixels {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Pixels {}
impl Pixels {
    pub fn png(&self) -> Result<Vec<u8>, image::ImageError> {
        use image::ImageEncoder;
        let mut bytes = Vec::new();
        let rgba: Vec<u8> = self
            .decoded
            .pixels
            .iter()
            .flat_map(|p| p.to_srgba_unmultiplied())
            .collect();
        image::codecs::png::PngEncoder::new(&mut bytes).write_image(
            &rgba,
            self.size[0] as u32,
            self.size[1] as u32,
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(bytes)
    }
    pub fn gpui(&self) -> Option<Arc<gpui::RenderImage>> {
        self.native
            .get_or_init(|| crate::gpui_pixels::from_color_image(&self.decoded))
            .clone()
    }
    pub(super) fn egui(&self, ui: &egui::Ui) -> &egui::TextureHandle {
        self.texture.get_or_init(|| {
            ui.ctx()
                .load_texture("chat-image", self.decoded.clone(), Default::default())
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub chip: Chip,
    pub original_size: bool,
    pub pixels: Option<Arc<Pixels>>,
    pub failed: bool,
    pub position: usize,
    pub count: usize,
    pub save_notice: Option<String>,
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Open(u64),
    Close(u64),
    Save(u64),
    OpenTab(u64),
    Zoom(u64),
    Step(u64, bool),
}

#[derive(Clone, Copy, PartialOrd, Ord, PartialEq, Eq)]
pub enum Row {
    History(usize), // Counted from the newest resumed message.
    Live(usize),    // Absolute position, including messages evicted from the front.
}

pub enum CodexImages<'a> {
    Mcp(&'a [Value]),
    Dynamic(&'a [Value]),
    Generated {
        data: &'a str,
        name: Option<&'a str>,
    },
    Path {
        path: &'a str,
        remote: bool,
    },
}
impl<'a> CodexImages<'a> {
    pub fn from_item(item: &'a Value) -> Option<Self> {
        match item["type"].as_str()? {
            "mcpToolCall" => {
                let parts = item["result"]["content"].as_array()?;
                parts
                    .iter()
                    .any(|p| p["type"] == "image")
                    .then_some(Self::Mcp(parts))
            }
            "dynamicToolCall" => {
                let parts = item["contentItems"].as_array()?;
                parts
                    .iter()
                    .any(|p| p["type"] == "inputImage")
                    .then_some(Self::Dynamic(parts))
            }
            "imageGeneration" => {
                let path = item["savedPath"].as_str().filter(|p| !p.is_empty());
                match item["result"].as_str().filter(|data| !data.is_empty()) {
                    Some(data) => Some(Self::Generated {
                        data,
                        name: path
                            .and_then(|p| p.rsplit(['/', '\\']).next())
                            .filter(|s| !s.is_empty()),
                    }),
                    None => path.map(|path| Self::Path {
                        path,
                        remote: item["remote"] == true,
                    }),
                }
            }
            "imageView" => item["path"]
                .as_str()
                .filter(|p| !p.is_empty())
                .map(|path| Self::Path {
                    path,
                    remote: item["remote"] == true,
                }),
            _ => None,
        }
    }
    pub fn caption(&self, item: &Value) -> String {
        if let Some(error) = item["error"]["message"].as_str() {
            return error.to_owned();
        }
        let mut text = match self {
            Self::Mcp(parts) | Self::Dynamic(parts) => parts
                .iter()
                .filter_map(|p| match p["type"].as_str() {
                    Some("text" | "inputText") => {
                        Some(p["text"].as_str().unwrap_or_default().to_owned())
                    }
                    Some("image" | "inputImage") => None,
                    kind => Some(format!("[{}]", kind.unwrap_or("content"))),
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => item["revisedPrompt"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        };
        if text.is_empty()
            && matches!(self, Self::Mcp(_))
            && !item["result"]["structuredContent"].is_null()
        {
            text = item["result"]["structuredContent"].to_string();
        }
        if item["status"] == "failed" || item["success"] == false {
            text = format!("{} {text}", crate::i18n::tr("Failed"));
        }
        text
    }
}
enum ThumbnailSource {
    Embedded(Arc<str>),
    Local(std::path::PathBuf),
}
struct LoadedThumbnail {
    pixels: Pixels,
    local_data: Option<Arc<str>>,
}
#[derive(Default)]
pub struct Gallery {
    rows: BTreeMap<Row, Vec<Image>>,
    retained_bytes: usize,
    pub viewer: Option<Viewer>,
    pub tab_request: Option<u64>,
    pending: Option<crate::native_connection::Pending<Pixels>>,
    thumbnails: std::collections::VecDeque<(u64, ThumbnailSource)>,
    loading_thumb: Option<crate::native_connection::Pending<LoadedThumbnail>>,
    scheduled: usize,
}
pub(crate) fn show_chips(ui: &mut egui::Ui, images: &[Chip]) -> Option<Action> {
    let mut image_action = None;
    ui.horizontal_wrapped(|ui| {
        for image in images {
            let clicked = if let Some(pixels) = &image.thumbnail {
                ui.add(egui::Image::new(pixels.egui(ui)).sense(egui::Sense::click()))
                    .on_hover_text(&image.label)
                    .clicked()
            } else {
                ui.add_enabled(image.available, egui::Button::new(&image.label))
                    .clicked()
            };
            if clicked {
                image_action = Some(Action::Open(image.id));
            }
        }
    });
    image_action
}

impl Gallery {
    pub fn record(&mut self, position: Row, content: &Value, cwd: Option<&std::path::Path>) {
        let Some(parts) = content.as_array() else {
            return;
        };
        let mut images = Vec::new();
        for part in parts {
            if !matches!(
                part["type"].as_str(),
                Some(
                    "image" | "Image" | "localImage" | "LocalImage" | "local_image" | "input_image"
                )
            ) {
                continue;
            }
            if images.len() >= 32 {
                break;
            }
            let url = part["image_url"]
                .as_str()
                .or_else(|| part["image_url"]["url"].as_str())
                .or_else(|| part["url"].as_str());
            let data = url
                .filter(|s| {
                    s.starts_with("data:image/")
                        && s.len() <= 16 * 1024 * 1024 - self.retained_bytes
                })
                .map(Arc::<str>::from);
            self.retained_bytes += data.as_ref().map_or(0, |d| d.len());
            let local_path = if data.is_none()
                && part["remote"] != true
                && let Some(cwd) = cwd
            {
                url.or_else(|| part["path"].as_str())
                    .and_then(|value| super::local_image::path(value, cwd))
            } else {
                None
            };
            let name = local_path
                .as_deref()
                .and_then(|p| p.file_name()?.to_str())
                .or_else(|| {
                    part["path"]
                        .as_str()
                        .and_then(|s| s.rsplit(['/', '\\']).next())
                        .filter(|s| !s.is_empty())
                });
            let label = name
                .map(|s| s.chars().take(160).collect())
                .unwrap_or_else(|| format!("Image #{}", images.len() + 1));
            let id = super::next_input_id();
            let source = data
                .clone()
                .map(ThumbnailSource::Embedded)
                .or_else(|| local_path.map(ThumbnailSource::Local));
            let thumbnail_scheduled = source.is_some() && self.scheduled < 256;
            if let Some(source) = source
                && thumbnail_scheduled
            {
                self.scheduled += 1;
                self.thumbnails.push_back((id, source));
            }
            images.push(Image {
                thumbnail_scheduled,
                chip: Chip {
                    id,
                    thumbnail: None,
                    label,
                    available: data.is_some(),
                },
                data,
            });
        }
        if !images.is_empty() {
            self.rows.insert(position, images);
        }
    }
    pub fn record_claude(&mut self, position: usize, parts: &[Value]) -> usize {
        self.record_blocks(Row::Live(position), parts)
    }

    pub(crate) fn record_blocks(&mut self, position: Row, parts: &[Value]) -> usize {
        self.record_inline(
            position,
            parts.iter().filter(|p| p["type"] == "image").map(|part| {
                let (mime, raw) = match part.get("source") {
                    Some(src) if src["type"] == "base64" => {
                        (src["media_type"].as_str(), src["data"].as_str()?)
                    }
                    None => (part["mimeType"].as_str(), part["data"].as_str()?),
                    _ => return None,
                };
                Some((mime, raw, None))
            }),
        )
    }

    fn record_inline<'a>(
        &mut self,
        position: Row,
        parts: impl Iterator<Item = Option<(Option<&'a str>, &'a str, Option<&'a str>)>>,
    ) -> usize {
        use base64::{
            Engine,
            engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
        };
        let mut normalized = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut skipped = 0;
        for part in parts {
            if normalized.len() == 4 {
                skipped += 1;
                continue;
            }
            let parsed = (|| {
                let (mime, raw, name) = part?;
                if !matches!(
                    mime,
                    None | Some("" | "image/png" | "image/gif" | "image/jpeg" | "image/webp")
                ) {
                    return None;
                }
                let mut encoded = Vec::new();
                for b in raw.bytes().filter(|b| !b.is_ascii_whitespace()) {
                    if encoded.len() >= (2usize * 1024 * 1024).div_ceil(3) * 4 {
                        return None;
                    }
                    encoded.push(match b {
                        b'-' => b'+',
                        b'_' => b'/',
                        other => other,
                    });
                }
                let bytes = STANDARD
                    .decode(&encoded)
                    .or_else(|_| STANDARD_NO_PAD.decode(&encoded))
                    .ok()?;
                if bytes.len() > 2 * 1024 * 1024 {
                    return None;
                }
                let (mime, ext) = match image::guess_format(&bytes).ok()? {
                    image::ImageFormat::Png => ("image/png", "png"),
                    image::ImageFormat::Gif => ("image/gif", "gif"),
                    image::ImageFormat::Jpeg => ("image/jpeg", "jpg"),
                    image::ImageFormat::WebP => ("image/webp", "webp"),
                    _ => return None,
                };
                Some((bytes, mime, ext, name))
            })();
            let Some((bytes, mime, ext, source_name)) = parsed else {
                skipped += 1;
                continue;
            };
            if seen.contains(&bytes) {
                continue;
            }
            let url = format!("data:{mime};base64,{}", STANDARD.encode(&bytes));
            seen.insert(bytes);
            let mut name = format!("image.{ext}");
            for n in 2.. {
                if !normalized.iter().any(|p: &Value| p["path"] == name) {
                    break;
                }
                name = format!("image-{n}.{ext}");
            }
            normalized.push(
                serde_json::json!({"type":"image","url":url,"path":source_name.unwrap_or(&name)}),
            );
        }
        self.record(position, &Value::Array(normalized), None);
        skipped
    }

    pub fn record_codex(
        &mut self,
        row: Row,
        tool: &CodexImages<'_>,
        cwd: Option<&std::path::Path>,
    ) -> usize {
        match tool {
            CodexImages::Mcp(parts) => self.record_blocks(row, parts),
            CodexImages::Dynamic(parts) => self.record_inline(
                row,
                parts
                    .iter()
                    .filter(|p| p["type"] == "inputImage")
                    .map(|part| {
                        let (mime, raw) = part["imageUrl"]
                            .as_str()?
                            .strip_prefix("data:")?
                            .split_once(";base64,")?;
                        Some((Some(mime), raw, None))
                    }),
            ),
            CodexImages::Generated { data, name } => {
                self.record_inline(row, std::iter::once(Some((None, *data, *name))))
            }
            CodexImages::Path { path, remote } => {
                self.record(
                    row,
                    &serde_json::json!([{"type":"localImage","path":path}]),
                    cwd.filter(|_| !remote),
                );
                0
            }
        }
    }
    pub fn forget(&mut self, position: usize) {
        if let Some(images) = self.rows.remove(&Row::Live(position)) {
            for image in images {
                self.retained_bytes -= image.data.as_ref().map_or(0, |data| data.len());
                self.thumbnails.retain(|(id, _)| *id != image.chip.id);
                if image.thumbnail_scheduled {
                    self.scheduled = self.scheduled.saturating_sub(1);
                }
                self.apply(Action::Close(image.chip.id));
            }
        }
    }
    pub fn chips(&self, history_len: usize, first_live: usize) -> BTreeMap<usize, Vec<Chip>> {
        self.rows
            .iter()
            .filter_map(|(row, images)| {
                let index = match row {
                    Row::History(n) => history_len.checked_sub(n + 1)?,
                    Row::Live(n) => history_len + n.checked_sub(first_live)?,
                };
                Some((index, images.iter().map(|i| i.chip.clone()).collect()))
            })
            .collect()
    }
    fn original(&self, id: u64) -> Option<(std::path::PathBuf, Vec<u8>)> {
        let v = self
            .viewer
            .as_ref()
            .filter(|v| v.chip.id == id && v.pixels.is_some())?;
        let image = self.rows.values().flatten().find(|i| i.chip.id == id)?;
        let (ext, bytes) = crate::markdown_preview::embedded_image_bytes(image.data.as_deref()?)?;
        let mut name = std::path::PathBuf::from(crate::download_name::suggest(&v.chip.label));
        name.set_extension(ext);
        Some((name, bytes))
    }
    pub fn document(&self, id: u64) -> Option<Result<crate::files::Document, String>> {
        let (name, bytes) = self.original(id)?;
        let p = self.viewer.as_ref()?.pixels.as_ref()?;
        Some(crate::files::Document::chat_image_copy(
            name.as_os_str(),
            bytes,
            &p.decoded,
        ))
    }
    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Open(id) => {
                let Some(row) = self
                    .rows
                    .values()
                    .find(|r| r.iter().any(|i| i.chip.id == id))
                else {
                    return;
                };
                let entries: Vec<_> = row.iter().filter(|i| i.chip.available).collect();
                let Some((position, image)) =
                    entries.iter().enumerate().find(|(_, i)| i.chip.id == id)
                else {
                    return;
                };
                let Some(data) = image.data.clone() else {
                    return;
                };
                self.pending = crate::native_connection::Pending::start(move || {
                    let decoded =
                        crate::markdown_preview::embedded_image(&data).ok_or("Unreadable image")?;
                    Ok(Pixels {
                        id,
                        size: decoded.size,
                        decoded,
                        native: OnceLock::new(),
                        texture: OnceLock::new(),
                    })
                })
                .ok();
                self.viewer = Some(Viewer {
                    chip: image.chip.clone(),
                    original_size: false,
                    pixels: None,
                    failed: self.pending.is_none(),
                    position: position + 1,
                    count: entries.len(),
                    save_notice: None,
                });
            }
            Action::OpenTab(id) => {
                if self
                    .viewer
                    .as_ref()
                    .is_some_and(|v| v.chip.id == id && v.pixels.is_some())
                {
                    self.tab_request = Some(id);
                }
            }
            Action::Save(id) => {
                let Some((name, bytes)) = self.original(id) else {
                    return;
                };
                let Some(dest) =
                    crate::download_name::choose_download_destination(name.as_os_str())
                else {
                    return;
                };
                self.viewer.as_mut().unwrap().save_notice =
                    Some(match crate::files::save_download(&dest, &bytes) {
                        Ok(()) => format!("{} {}", crate::i18n::tr("Saved to"), dest.display()),
                        Err(error) => error.to_string(),
                    });
            }
            Action::Step(id, forward) => {
                let Some(v) = self
                    .viewer
                    .as_ref()
                    .filter(|v| v.chip.id == id && v.count > 1)
                else {
                    return;
                };
                let next = if forward {
                    v.position % v.count
                } else {
                    (v.position + v.count - 2) % v.count
                };
                let target = self
                    .rows
                    .values()
                    .find(|r| r.iter().any(|i| i.chip.id == id))
                    .and_then(|r| r.iter().filter(|i| i.chip.available).nth(next))
                    .map(|i| i.chip.id);
                if let Some(target) = target {
                    self.apply(Action::Open(target));
                }
            }
            Action::Zoom(id) => {
                if let Some(v) = self.viewer.as_mut().filter(|v| v.chip.id == id) {
                    v.original_size = !v.original_size;
                }
            }
            Action::Close(id) => {
                if self.viewer.as_ref().is_some_and(|v| v.chip.id == id) {
                    self.viewer = None;
                    self.pending = None;
                }
            }
        }
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(done) = self
            .loading_thumb
            .as_ref()
            .and_then(crate::native_connection::Pending::poll)
        {
            self.loading_thumb = None;
            if let Ok(p) = done
                && let Some(img) = self
                    .rows
                    .values_mut()
                    .flatten()
                    .find(|i| i.chip.id == p.pixels.id)
            {
                if let Some(data) = p.local_data {
                    if data.len() > 16 * 1024 * 1024 - self.retained_bytes {
                        return true;
                    }
                    self.retained_bytes += data.len();
                    img.data = Some(data);
                    img.chip.available = true;
                }
                img.chip.thumbnail = Some(Arc::new(p.pixels));
                if let Some(viewer) = &mut self.viewer
                    && let Some(row) = self
                        .rows
                        .values()
                        .find(|row| row.iter().any(|i| i.chip.id == viewer.chip.id))
                {
                    let mut available = row.iter().filter(|i| i.chip.available);
                    if let Some(index) = available.position(|i| i.chip.id == viewer.chip.id) {
                        viewer.position = index + 1;
                        viewer.count = viewer.position + available.count();
                    }
                }
                changed = true;
            }
        }
        if self.loading_thumb.is_none()
            && let Some((id, source)) = self.thumbnails.pop_front()
        {
            self.loading_thumb = crate::native_connection::Pending::start(move || {
                let (data, local_data) = match source {
                    ThumbnailSource::Embedded(data) => (data, None),
                    ThumbnailSource::Local(path) => {
                        let data: Arc<str> = super::local_image::read(&path)
                            .ok_or("Unreadable image")?
                            .into();
                        (data.clone(), Some(data))
                    }
                };
                let original =
                    crate::markdown_preview::embedded_image(&data).ok_or("Unreadable image")?;
                let [w, h] = original.size;
                let factor = (128. / w as f32).min(96. / h as f32).min(1.);
                let size = [
                    ((w as f32 * factor).round() as usize).max(1),
                    ((h as f32 * factor).round() as usize).max(1),
                ];
                let mut small = Vec::with_capacity(size[0] * size[1]);
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        small.push(original[(x * w / size[0], y * h / size[1])]);
                    }
                }
                Ok(LoadedThumbnail {
                    local_data,
                    pixels: Pixels {
                        id,
                        size,
                        decoded: egui::ColorImage::new(size, small),
                        native: OnceLock::new(),
                        texture: OnceLock::new(),
                    },
                })
            })
            .ok();
        }
        let Some(result) = self
            .pending
            .as_ref()
            .and_then(crate::native_connection::Pending::poll)
        else {
            return changed;
        };
        self.pending = None;
        if let Some(v) = self.viewer.as_mut() {
            match result {
                Ok(p) => v.pixels = Some(Arc::new(p)),
                Err(_) => v.failed = true,
            }
        }
        true
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        let Some(v) = &self.viewer else {
            return;
        };
        let id = v.chip.id;
        let mut action = None;
        let modal = egui::Modal::new(egui::Id::new(("chat-image", id))).show(ctx, |ui| {
            ui.set_max_size(ctx.content_rect().size() * 0.85);
            ui.horizontal(|ui| {
                ui.label(&v.chip.label);
                if v.count > 1 {
                    if ui.button("←").clicked() || ui.input(|i| i.key_pressed(egui::Key::ArrowLeft))
                    {
                        action = Some(Action::Step(id, false));
                    }
                    ui.label(format!("{} / {}", v.position, v.count));
                    if ui.button("→").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::ArrowRight))
                    {
                        action = Some(Action::Step(id, true));
                    }
                }
                if let Some(p) = &v.pixels {
                    ui.label(format!("{} × {}", p.size[0], p.size[1]));
                    if ui.button(crate::i18n::tr("Copy image")).clicked() {
                        ctx.copy_image(p.decoded.clone());
                    }
                    if ui.button(crate::i18n::tr("Open in image tab")).clicked() {
                        action = Some(Action::OpenTab(id));
                    }
                    if ui.button(crate::i18n::tr("Save image as…")).clicked() {
                        action = Some(Action::Save(id));
                    }
                }
                if ui.button(crate::i18n::tr("Close")).clicked() {
                    action = Some(Action::Close(id));
                }
            });
            if let Some(notice) = &v.save_notice {
                ui.label(notice);
            }
            if let Some(p) = &v.pixels {
                let tex = p.egui(ui);
                let response = if v.original_size {
                    egui::ScrollArea::both()
                        .show(ui, |ui| {
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(tex.size_vec2())
                                    .sense(egui::Sense::click()),
                            )
                        })
                        .inner
                } else {
                    crate::files::show_fitted_image(ui, tex)
                };
                if response.clicked() {
                    action = Some(Action::Zoom(id));
                }
            } else if v.failed {
                ui.label(crate::i18n::tr("Image could not be read."));
            } else {
                ui.spinner();
            }
        });
        if modal.should_close() {
            action = Some(Action::Close(id));
        }
        if let Some(action) = action {
            self.apply(action);
        }
    }
}
