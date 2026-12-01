//! Read-only Office/OpenDocument content decoded in a disposable resource-limited worker.
use crate::i18n::tr;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};
mod parse;
const MAX_INPUT: usize = 32 * 1024 * 1024;
const MAX_OUTPUT: usize = 8 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct TextLink {
    pub range: std::ops::Range<usize>,
    pub target: String,
}

fn allowed_link(target: &str) -> bool {
    if target.len() > 8192 || target.trim() != target || target.chars().any(char::is_control) {
        return false;
    }
    url::Url::parse(target).is_ok_and(|url| match url.scheme() {
        "http" | "https" => url.has_host() && url.username().is_empty() && url.password().is_none(),
        "mailto" => !url.path().is_empty(),
        _ => false,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CharacterStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StyledRange {
    pub range: std::ops::Range<usize>,
    pub style: CharacterStyle,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Paragraph {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<Vec<Vec<String>>>,
    pub heading: u8,
    pub list_depth: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<TextLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<StyledRange>,
    pub text: String,
}
impl Paragraph {
    // Both validated lists are ordered and non-overlapping within each list.
    // Combine their boundaries so a link can contain several character styles.
    pub fn runs(
        &self,
    ) -> impl Iterator<Item = (std::ops::Range<usize>, CharacterStyle, Option<&str>)> {
        let mut links = self.links.iter().peekable();
        let mut styles = self.styles.iter().peekable();
        let mut start = 0;
        std::iter::from_fn(move || {
            if start == self.text.len() {
                return None;
            }
            let mut end = self.text.len();
            let mut target = None;
            if let Some(link) = links.peek() {
                if link.range.start <= start {
                    end = link.range.end;
                    target = Some(link.target.as_str());
                } else {
                    end = link.range.start;
                }
            }
            let mut style = CharacterStyle::default();
            if let Some(span) = styles.peek() {
                if span.range.start <= start {
                    end = end.min(span.range.end);
                    style = span.style;
                } else {
                    end = end.min(span.range.start);
                }
            }
            if styles.peek().is_some_and(|span| span.range.end == end) {
                styles.next();
            }
            if links.peek().is_some_and(|link| link.range.end == end) {
                links.next();
            }
            let range = start..end;
            start = end;
            Some((range, style, target))
        })
    }
}
#[derive(Serialize, Deserialize)]
struct Section {
    title: String,
    paragraphs: Vec<Paragraph>,
    rows: Vec<Vec<String>>,
    omitted_rows: usize,
    omitted_cols: usize,
    start_row: u32,
    start_col: u32,
}
#[derive(Serialize, Deserialize)]
struct Book {
    sections: Vec<Section>,
    truncated: bool,
}
impl Book {
    fn validate(&self, extension: &str) -> Result<(), String> {
        let mut bytes = 0usize;
        let mut cells = 0usize;
        if (self.sections.is_empty() && !is_workbook(extension) && !is_presentation(extension))
            || self.sections.len() > 200
        {
            return Err("Office section limit reached".into());
        }
        for page in &self.sections {
            if page.title.len() > 4096
                || page.paragraphs.len() > 20000
                || page.rows.len() > 5000
                || page.start_row > 1048575
                || page.start_col > 16383
            {
                return Err("Invalid Office preview dimensions".into());
            }
            bytes += page.title.len();
            for paragraph in &page.paragraphs {
                if paragraph.heading > 6 {
                    return Err("Invalid Office heading level".into());
                }
                bytes += paragraph.text.len();
                let mut previous_end = 0;
                for span in &paragraph.styles {
                    if span.range.start < previous_end
                        || span.range.is_empty()
                        || paragraph.text.get(span.range.clone()).is_none()
                    {
                        return Err("Invalid Office text style range".into());
                    }
                    previous_end = span.range.end;
                }
                previous_end = 0;
                for link in &paragraph.links {
                    if link.range.start < previous_end
                        || link.range.is_empty()
                        || paragraph.text.get(link.range.clone()).is_none()
                        || !allowed_link(&link.target)
                    {
                        return Err("Invalid Office hyperlink".into());
                    }
                    previous_end = link.range.end;
                    bytes += link.target.len();
                }
                if let Some(rows) = &paragraph.table {
                    if rows.len() > 5000 || rows.iter().any(|row| row.len() > 200) {
                        return Err("Invalid document table dimensions".into());
                    }
                    cells += rows.iter().map(Vec::len).sum::<usize>();
                    bytes += rows.iter().flatten().map(String::len).sum::<usize>();
                }
            }
            for row in &page.rows {
                if row.len() > 200 {
                    return Err("Office column limit reached".into());
                }
                cells += row.len();
                for value in row {
                    if value.len() > 4096 {
                        return Err("Office cell limit reached".into());
                    }
                    bytes += value.len();
                }
            }
        }
        if bytes > 3 * 1024 * 1024 || cells > 100000 {
            return Err("Office content limit reached".into());
        }
        Ok(())
    }
}
fn show_paragraphs(ui: &mut egui::Ui, paragraphs: &[Paragraph], open: &mut impl FnMut(&str)) {
    for (index, paragraph) in paragraphs.iter().enumerate() {
        if let Some(rows) = &paragraph.table {
            egui::Grid::new(("office-table", index))
                .striped(true)
                .show(ui, |ui| {
                    for row in rows {
                        for cell in row {
                            ui.label(cell);
                        }
                        ui.end_row();
                    }
                });
        } else if !paragraph.links.is_empty() || !paragraph.styles.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                if paragraph.list_depth > 0 && paragraph.heading == 0 {
                    ui.add_space(f32::from(paragraph.list_depth) * 20.);
                    ui.label("• ");
                }
                let bold_family = egui::FontFamily::Name("Office Bold".into());
                let bold_available =
                    ui.fonts(|fonts| fonts.definitions().families.contains_key(&bold_family));
                for (range, style, target) in paragraph.runs() {
                    let mut label = egui::RichText::new(&paragraph.text[range]);
                    if paragraph.heading > 0 {
                        label = label.size(heading_size(paragraph.heading));
                    }
                    if paragraph.heading > 0 || style.bold {
                        label = label.strong();
                        if bold_available {
                            label = label.family(bold_family.clone());
                        }
                    }
                    if style.italic {
                        label = label.italics();
                    }
                    if style.underline {
                        label = label.underline();
                    }
                    if let Some(url) = target {
                        if ui.link(label).on_hover_text(url).clicked() {
                            open(url);
                        }
                    } else {
                        ui.add(egui::Label::new(label).selectable(true));
                    }
                }
            });
        } else if paragraph.heading > 0 {
            ui.label(
                egui::RichText::new(&paragraph.text)
                    .strong()
                    .size(heading_size(paragraph.heading)),
            );
        } else if paragraph.list_depth > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(f32::from(paragraph.list_depth) * 20.);
                ui.label("•");
                ui.add(egui::Label::new(&paragraph.text).selectable(true));
            });
        } else {
            ui.add(egui::Label::new(&paragraph.text).selectable(true));
        }
    }
}

pub(crate) fn workbook_limit_notice(rows: usize, cols: usize, french: bool) -> Option<String> {
    use crate::rich_previews::MAX_SHEET_ROWS;
    match (rows, cols, french) {
        (0, 0, _) => None,
        (_, 0, true) => Some(format!(
            "Seules les {MAX_SHEET_ROWS} premières lignes sont affichées ({rows} de plus)."
        )),
        (_, 0, false) => Some(format!(
            "Only the first {MAX_SHEET_ROWS} rows are shown ({rows} more)."
        )),
        (_, _, true) => Some(format!(
            "Hors de la zone affichée : {rows} ligne(s), {cols} colonne(s)."
        )),
        (_, _, false) => Some(format!(
            "Outside the displayed range: {rows} row(s), {cols} column(s)."
        )),
    }
}

pub(crate) fn heading_size(level: u8) -> f32 {
    match level {
        1 => 26.,
        2 => 21.,
        3 => 18.,
        4 => 16.,
        5 => 14.,
        _ => 13.,
    }
}
fn is_presentation(extension: &str) -> bool {
    matches!(extension, "pptx" | "odp")
}
fn is_workbook(extension: &str) -> bool {
    matches!(extension, "xlsx" | "xlsm" | "ods")
}
pub fn supported(extension: &str) -> bool {
    matches!(
        extension,
        "docx" | "odt" | "pptx" | "odp" | "xlsx" | "xlsm" | "ods"
    )
}
pub fn worker() -> Result<(), String> {
    let mut gate = [0];
    std::io::stdin()
        .read_exact(&mut gate)
        .map_err(|_| "Missing document worker gate")?;
    if gate != [1] {
        return Err("Invalid document worker gate".into());
    }
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 5 || !supported(&args[4]) {
        return Err("Invalid document worker arguments".into());
    }
    let mut bytes = Vec::new();
    File::open(&args[2])
        .map_err(|_| "Cannot read Office input")?
        .take((MAX_INPUT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read Office input")?;
    if bytes.len() > MAX_INPUT {
        return Err("Office input exceeds 32 MiB".into());
    }
    let book = parse::parse(&bytes, &args[4])?;
    let output = serde_json::to_vec(&book).map_err(|_| "Cannot encode Office preview")?;
    if output.len() > MAX_OUTPUT {
        return Err("Office preview exceeds limit".into());
    }
    std::fs::write(&args[3], output).map_err(|_| "Cannot save Office preview".into())
}
fn decode(bytes: &[u8], extension: &str, cancel: &AtomicBool) -> Result<Book, String> {
    let _slot = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Office preview cancelled".into());
        }
        match crate::pdf::RENDER_SLOT.try_lock() {
            Ok(lock) => break lock,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(_) => return Err("Document worker unavailable".into()),
        }
    };
    let directory = tempfile::tempdir().map_err(|_| "Cannot create document workspace")?;
    let input = directory.path().join("input");
    let output = directory.path().join("preview.json");
    std::fs::write(&input, bytes).map_err(|_| "Cannot prepare document")?;
    let mut command =
        Command::new(std::env::current_exe().map_err(|_| "Cannot locate document worker")?);
    crate::agent_env::clean_command(&mut command);
    command
        .arg("--office-worker")
        .arg(&input)
        .arg(&output)
        .arg(extension)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = crate::pdf::Process(
        command
            .spawn()
            .map_err(|_| "Cannot start document worker")?,
    );
    #[cfg(windows)]
    let _job = crate::pdf::Job::attach(&child.0)?;
    child
        .0
        .stdin
        .take()
        .ok_or("Missing document worker gate")?
        .write_all(&[1])
        .map_err(|_| "Document worker gate failed")?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Office preview cancelled".into());
        }
        if Instant::now() >= deadline {
            return Err("Office preview exceeded 20 seconds".into());
        }
        if let Some(status) = child.0.try_wait().map_err(|_| "Document worker failed")? {
            if !status.success() {
                return Err("Office preview failed: unsupported, damaged, encrypted or resource limit reached".into());
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut result = Vec::new();
    File::open(output)
        .map_err(|_| "Missing Office preview")?
        .take((MAX_OUTPUT + 1) as u64)
        .read_to_end(&mut result)
        .map_err(|_| "Cannot read Office preview")?;
    if result.len() > MAX_OUTPUT {
        return Err("Office output exceeds limit".into());
    }
    let book: Book = serde_json::from_slice(&result).map_err(|_| "Invalid Office preview")?;
    book.validate(extension)?;
    Ok(book)
}
pub struct OfficeView {
    bytes: Arc<Vec<u8>>,
    extension: String,
    book: Option<Book>,
    pending: Option<Receiver<Result<Book, String>>>,
    cancel: Arc<AtomicBool>,
    selected: usize,
    error: String,
    summary: Option<Arc<OfficeSummary>>,
}
#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct OfficeSummary {
    pub slides: Option<Vec<Vec<Paragraph>>>,
    pub omitted_rows: usize,
    pub omitted_cols: usize,
    pub workbook: bool,
    pub section_titles: Vec<String>,
    pub selected: usize,
    pub paragraphs: Vec<Paragraph>,
    pub sheet: Option<Arc<crate::rich_previews::SheetTable>>,
    pub truncated: bool,
    pub busy: bool,
    pub error: String,
}

impl OfficeView {
    pub(crate) fn is_rendering(&self) -> bool {
        self.pending.is_some()
    }

    fn poll_completed(&mut self) {
        let result = match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => result,
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                Err("Office renderer stopped without returning a preview.".into())
            }
            _ => return,
        };
        self.pending = None;
        self.summary = None;
        match result {
            Ok(book) => self.book = Some(book),
            Err(error) => self.error = error,
        }
    }

    pub fn gpui_poll_summary(&mut self) -> Arc<OfficeSummary> {
        self.poll_completed();
        if let Some(summary) = &self.summary {
            return summary.clone();
        }
        if self.book.is_none() && self.error.is_empty() && self.pending.is_none() {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let bytes = self.bytes.clone();
            let extension = self.extension.clone();
            let cancel = self.cancel.clone();
            std::thread::spawn(move || {
                let _ = tx.send(decode(&bytes, &extension, &cancel));
            });
        }
        let summary = if let Some(book) = &self.book {
            let idx = self.selected.min(book.sections.len().saturating_sub(1));
            let page = book.sections.get(idx);
            let sheet =
                page.filter(|p| !p.rows.is_empty())
                    .map(|page| crate::rich_previews::SheetTable {
                        first_row_is_header: false,
                        rows: page.rows.clone(),
                        start_row: page.start_row as usize,
                        start_col: page.start_col as usize,
                        truncated_rows: page.omitted_rows,
                        truncated_cols: page.omitted_cols,
                        delimiter_label: "Workbook sheet",
                    });
            OfficeSummary {
                slides: is_presentation(&self.extension).then(|| {
                    book.sections
                        .iter()
                        .map(|page| page.paragraphs.clone())
                        .collect()
                }),
                workbook: is_workbook(&self.extension),
                omitted_rows: page.map_or(0, |p| p.omitted_rows),
                omitted_cols: page.map_or(0, |p| p.omitted_cols),
                section_titles: book.sections.iter().map(|s| s.title.clone()).collect(),
                selected: idx,
                paragraphs: page
                    .into_iter()
                    .flat_map(|p| &p.paragraphs)
                    .cloned()
                    .collect(),
                sheet: sheet.map(Arc::new),
                truncated: book.truncated,
                busy: self.pending.is_some(),
                error: self.error.clone(),
            }
        } else {
            OfficeSummary {
                workbook: is_workbook(&self.extension),
                busy: self.pending.is_some(),
                error: self.error.clone(),
                ..Default::default()
            }
        };
        let summary = Arc::new(summary);
        // Keep completed content stable across frames; pending summaries are tiny
        // and must be polled until the worker delivers its result.
        if !summary.busy {
            self.summary = Some(summary.clone());
        }
        summary
    }

    pub fn select_section(&mut self, idx: usize) {
        if self.selected != idx {
            self.selected = idx;
            self.summary = None;
        }
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(|_| "Cannot open Office document")?
            .take((MAX_INPUT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read Office document")?;
        if bytes.len() > MAX_INPUT {
            return Err("Office input exceeds 32 MiB".into());
        }
        Ok(Self {
            bytes: Arc::new(bytes),
            extension: path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase(),
            book: None,
            pending: None,
            cancel: Arc::new(AtomicBool::new(false)),
            selected: 0,
            error: String::new(),
            summary: None,
        })
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.show_with_links(ui, |url| ctx.open_url(egui::OpenUrl::new_tab(url)));
    }
    pub fn show_with_links(&mut self, ui: &mut egui::Ui, mut open: impl FnMut(&str)) {
        ui.small(tr("Read-only content preview · macros and formulas are not executed · formatting may differ"));
        self.poll_completed();
        if let Some(book) = &self.book {
            if book.truncated {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    tr("Preview truncated at the document limits."),
                );
            }
            if book.sections.is_empty() {
                ui.label(tr(if is_presentation(&self.extension) {
                    "This presentation has no slide."
                } else {
                    "This workbook has no sheet."
                }));
                return;
            }
            if is_presentation(&self.extension) {
                egui::ScrollArea::vertical()
                    .id_salt("office-slides")
                    .show(ui, |ui| {
                        for (index, page) in book.sections.iter().enumerate() {
                            ui.push_id(index, |ui| {
                                egui::Frame::group(ui.style()).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let label = if crate::i18n::is_french() {
                                        "Diapositive"
                                    } else {
                                        "Slide"
                                    };
                                    ui.small(format!("{label} {}", index + 1));
                                    show_paragraphs(ui, &page.paragraphs, &mut open);
                                });
                            });
                            ui.add_space(8.0);
                        }
                    });
                return;
            }
            if !is_workbook(&self.extension) {
                let paragraphs = &book.sections[0].paragraphs;
                egui::ScrollArea::vertical()
                    .id_salt("office-document")
                    .show(ui, |ui| {
                        if paragraphs.is_empty() {
                            ui.label(tr("This document has no text."));
                        } else {
                            show_paragraphs(ui, paragraphs, &mut open);
                        }
                    });
                return;
            }
            let french = crate::i18n::is_french();
            let previous_section = self.selected;
            egui::TopBottomPanel::bottom(ui.id().with("office-tabs")).show_inside(ui, |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, page) in book.sections.iter().enumerate() {
                            ui.selectable_value(&mut self.selected, i, &page.title);
                        }
                        ui.small(if french { "Lecture seule" } else { "Read-only" });
                    });
                });
            });
            if previous_section != self.selected {
                self.summary = None;
            }
            let summary = self.gpui_poll_summary();
            if let Some(notice) =
                workbook_limit_notice(summary.omitted_rows, summary.omitted_cols, french)
            {
                egui::TopBottomPanel::bottom(ui.id().with("office-limit")).show_inside(ui, |ui| {
                    ui.small(notice);
                });
            }
            if let Some(sheet) = &summary.sheet {
                crate::rich_previews::show_sheet_grid(ui, ("office-sheet", self.selected), sheet);
            } else if summary.omitted_rows == 0 && summary.omitted_cols == 0 {
                ui.label(tr("This sheet is empty."));
            }
        } else if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
        } else if self.pending.is_none() {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let bytes = self.bytes.clone();
            let extension = self.extension.clone();
            let cancel = self.cancel.clone();
            std::thread::spawn(move || {
                let _ = tx.send(decode(&bytes, &extension, &cancel));
            });
        }
        if self.pending.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }
    #[cfg(feature = "visual-test")]
    pub fn prime(&mut self) -> Result<(), String> {
        self.book = Some(decode(&self.bytes, &self.extension, &self.cancel)?);
        self.summary = None;
        Ok(())
    }
}
impl Drop for OfficeView {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
#[cfg_attr(not(test), allow(dead_code))]
fn column(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}
#[cfg(test)]
mod tests;

mod fixtures;
pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    let cancel = AtomicBool::new(false);
    let book = decode(&fixtures::document(), "docx", &cancel)?;
    if book.sections[0].paragraphs[1].text != "A & B" {
        return Err("Original document text changed".into());
    }
    let book = decode(&fixtures::spreadsheet(), "xlsx", &cancel)?;
    if book.sections[0].rows[0][2] != "43" {
        return Err("Cached spreadsheet value changed".into());
    }
    if decode(b"broken", "docx", &cancel).is_ok() {
        return Err("Damaged archive accepted".into());
    }
    cancel.store(true, Ordering::Relaxed);
    if decode(&fixtures::document(), "docx", &cancel).is_ok() {
        return Err("Cancelled worker accepted".into());
    }
    println!("Office native worker acceptance passed");
    Ok(())
}
