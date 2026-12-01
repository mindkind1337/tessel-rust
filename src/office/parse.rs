use super::{Book, Paragraph, Section};
use calamine::Reader;
use quick_xml::{Reader as Xml, events::Event};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
};
const TEXT_LIMIT: usize = 2 * 1024 * 1024;
fn archive(bytes: &[u8]) -> Result<zip::ZipArchive<Cursor<&[u8]>>, String> {
    let z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid Office archive")?;
    if z.len() > 20000 {
        return Err("Office archive has too many entries".into());
    }
    Ok(z)
}
fn xml(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<String, String> {
    let f = z
        .by_name(name)
        .map_err(|_| "Office document is missing required content")?;
    if f.size() > 8 * 1024 * 1024 {
        return Err("Office XML exceeds 8 MiB".into());
    }
    let mut bytes = Vec::new();
    f.take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read Office content")?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("Office XML exceeds 8 MiB".into());
    }
    let source = String::from_utf8(bytes).map_err(|_| "Office XML must be UTF-8")?;
    validate_xml(&source)?;
    Ok(source)
}
fn validate_xml(source: &str) -> Result<(), String> {
    let mut reader = Xml::from_str(source);
    let mut depth = 0usize;
    let mut roots = 0usize;
    for _ in 0..500_000 {
        let event = reader.read_event().map_err(|_| "Invalid Office XML")?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                if depth == 0 {
                    roots += 1;
                }
                if !empty {
                    depth += 1;
                }
                if depth > 128 || roots > 1 {
                    return Err("Invalid Office XML structure".into());
                }
                for attribute in e.attributes() {
                    attribute.map_err(|_| "Invalid Office XML attribute")?;
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or("Invalid Office XML structure")?;
            }
            Event::DocType(_) => return Err("Office XML DTDs are refused".into()),
            Event::Eof => {
                return if depth == 0 && roots == 1 {
                    Ok(())
                } else {
                    Err("Incomplete Office XML".into())
                };
            }
            Event::Text(e) if depth == 0 && !e.as_ref().trim().is_empty() => {
                return Err("Text outside Office XML root".into());
            }
            _ => {}
        }
    }
    Err("Office XML complexity limit reached".into())
}
fn attribute(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == name)
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.into_owned())
        })
}
fn numbered_heading(name: &str, prefix: &str) -> Option<u8> {
    let digit = name.strip_prefix(prefix)?.trim_start();
    match digit.as_bytes() {
        [level @ b'1'..=b'6'] => Some(level - b'0'),
        _ => None,
    }
}

fn word_headings(source: &str) -> Result<HashMap<String, u8>, String> {
    // xml() validates structure and size before this pass.
    let mut styles = HashMap::new();
    let mut reader = Xml::from_str(source);
    let mut style = None;
    let mut depth = 0;
    loop {
        let event = reader.read_event().map_err(|_| "Invalid Word styles")?;
        let starts = matches!(&event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                if starts && e.name().as_ref() == "w:style" {
                    style = attribute(&e, "w:styleId").map(|id| (id, depth + 1));
                } else if e.name().as_ref() == "w:name"
                    && let Some((id, parent)) = &style
                    && *parent == depth
                    && let Some(level) = attribute(&e, "w:val")
                        .and_then(|s| numbered_heading(&s.to_ascii_lowercase(), "heading"))
                {
                    styles.insert(id.clone(), level);
                }
                if starts {
                    depth += 1;
                }
            }
            Event::End(_) => {
                if style.as_ref().is_some_and(|(_, parent)| *parent == depth) {
                    style = None;
                }
                depth -= 1;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(styles)
}
fn relationship_targets(
    zip: &mut zip::ZipArchive<Cursor<&[u8]>>,
    part: &str,
    external: bool,
) -> Result<HashMap<String, String>, String> {
    let mut targets = HashMap::new();
    if !zip.file_names().any(|name| name.is_ok_and(|n| n == part)) {
        return Ok(targets);
    }
    let source = xml(zip, part)?;
    let mut reader = Xml::from_str(&source);
    loop {
        match reader
            .read_event()
            .map_err(|_| "Invalid Office relationships")?
        {
            Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "Relationship" => {
                if (attribute(&e, "TargetMode").as_deref() == Some("External")) == external
                    && let (Some(id), Some(target)) = (attribute(&e, "Id"), attribute(&e, "Target"))
                    && (!external || super::allowed_link(&target))
                {
                    targets.insert(id, target);
                }
            }
            Event::Eof => return Ok(targets),
            _ => {}
        }
    }
}
fn text_page(
    source: &str,
    title: String,
    odf: bool,
    styles: &HashMap<String, u8>,
    document: bool,
    word_links: &HashMap<String, String>,
) -> Result<Section, String> {
    let mut reader = Xml::from_str(source);
    let mut text = String::new();
    let mut links = Vec::new();
    let mut pending_link = None;
    let mut text_styles = Vec::new();
    let mut run_start = None;
    let mut run_style = super::CharacterStyle::default();
    let mut run_properties = false;
    let mut paragraphs = Vec::new();
    let mut capture = 0usize;
    let mut heading = 0;
    let mut list_depth = 0u8;
    let mut table_depth = 0usize;
    let mut rows = Vec::<Vec<String>>::new();
    let mut cell_open = false;
    let mut cell_paragraphs = 0usize;
    let mut row_open = false;
    let mut cells = 0usize;
    let mut odf_depth = 0u8;
    let mut numbering = false;
    let mut total = 0usize;
    let mut events = 0usize;
    loop {
        events += 1;
        if events > 500000 {
            return Err("Office XML complexity limit reached".into());
        }
        let event = reader.read_event().map_err(|_| "Invalid Office XML")?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let n = e.name();
                let n = n.as_ref();
                if n == "w:r" && document && !odf && table_depth == 0 && !empty {
                    run_start = Some(text.len());
                    run_style = super::CharacterStyle::default();
                } else if n == "w:rPr" && run_start.is_some() {
                    run_properties = !empty;
                } else if run_properties && matches!(n, "w:b" | "w:i" | "w:u") {
                    let on = !attribute(&e, "w:val").is_some_and(|v| {
                        matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "none")
                    });
                    match n {
                        "w:b" => run_style.bold = on,
                        "w:i" => run_style.italic = on,
                        _ => run_style.underline = on,
                    }
                }
                if odf && matches!(n, "text:note" | "office:annotation") {
                    if !empty {
                        reader
                            .read_to_end(e.name())
                            .map_err(|_| "Invalid OpenDocument note")?;
                    }
                    continue;
                }
                if document && matches!(n, "w:tbl" | "table:table") && !empty {
                    table_depth += 1;
                } else if table_depth == 1 {
                    if matches!(n, "w:tr" | "table:table-row") {
                        if rows.len() >= 5000 {
                            return Err("Office table row limit reached".into());
                        }
                        rows.push(Vec::new());
                        row_open = !empty;
                    } else if row_open
                        && matches!(n, "w:tc" | "table:table-cell" | "table:covered-table-cell")
                        && let Some(row) = rows.last_mut()
                    {
                        if row.len() >= 200 || cells >= 100000 {
                            return Err("Office table cell limit reached".into());
                        }
                        row.push(String::new());
                        cells += 1;
                        cell_open = !empty;
                        cell_paragraphs = 0;
                    }
                }
                if odf && document && capture > 0 && table_depth == 0 && n == "text:a" && !empty {
                    pending_link = attribute(&e, "xlink:href")
                        .filter(|target| super::allowed_link(target))
                        .map(|target| (text.len(), target));
                }
                if document && !odf && table_depth == 0 && n == "w:hyperlink" && !empty {
                    pending_link = attribute(&e, "r:id")
                        .and_then(|id| word_links.get(&id))
                        .map(|target| (text.len(), target.clone()));
                }
                if odf && n == "text:list" && !empty {
                    odf_depth = odf_depth.saturating_add(1);
                }
                if matches!(n, "w:p" | "a:p" | "text:p" | "text:h") {
                    if cell_open && let Some(cell) = rows.last_mut().and_then(|row| row.last_mut())
                    {
                        if cell_paragraphs > 0 {
                            cell.push('\n');
                            total += 1;
                        }
                        cell_paragraphs += 1;
                    }
                    if table_depth == 0 && !text.trim().is_empty() {
                        paragraphs.push(Paragraph {
                            table: None,
                            heading,
                            list_depth,
                            links: std::mem::take(&mut links),
                            styles: std::mem::take(&mut text_styles),
                            text: std::mem::take(&mut text),
                        });
                    }
                    list_depth = if n == "text:p" { odf_depth } else { 0 };
                    numbering = false;
                    heading = if n == "text:h" {
                        attribute(&e, "text:outline-level")
                            .and_then(|s| s.parse::<i32>().ok())
                            .unwrap_or(1)
                            .clamp(1, 6) as u8
                    } else {
                        0
                    };
                }
                if !empty && (matches!(n, "w:t" | "a:t") || odf && matches!(n, "text:p" | "text:h"))
                {
                    capture += 1;
                }
                if n == "w:numPr" {
                    numbering = !empty;
                    list_depth = 1;
                } else if numbering && n == "w:ilvl" {
                    list_depth = attribute(&e, "w:val")
                        .and_then(|v| v.parse::<u8>().ok())
                        .unwrap_or(0)
                        .saturating_add(1);
                }
                if n == "w:pStyle"
                    && let Some(id) = attribute(&e, "w:val")
                {
                    let lower = id.to_ascii_lowercase();
                    heading = styles
                        .get(&id)
                        .copied()
                        .or_else(|| numbered_heading(&lower, "heading"))
                        .or_else(|| numbered_heading(&lower, "titre"))
                        .or_else(|| (lower == "title").then_some(1))
                        .unwrap_or(0);
                }
                if matches!(n, "w:tab" | "text:tab") {
                    text.push('\t');
                    total += 1;
                }
                if matches!(n, "w:br" | "w:cr" | "a:br" | "text:line-break") {
                    text.push('\n');
                    total += 1;
                }
                if n == "w:noBreakHyphen" {
                    text.push('‑');
                    total += '‑'.len_utf8();
                }
                if n == "text:s" {
                    let count = attribute(&e, "text:c")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(100);
                    text.extend(std::iter::repeat_n(' ', count));
                    total += count;
                }
            }
            Event::End(e) => {
                let n = e.name();
                let n = n.as_ref();
                if n == "w:rPr" {
                    run_properties = false;
                }
                if n == "w:r"
                    && let Some(start) = run_start.take()
                    && start < text.len()
                    && run_style != super::CharacterStyle::default()
                {
                    text_styles.push(super::StyledRange {
                        range: start..text.len(),
                        style: run_style,
                    });
                }
                if matches!(n, "text:a" | "w:hyperlink")
                    && let Some((start, target)) = pending_link.take()
                    && start < text.len()
                {
                    total += target.len();
                    links.push(super::TextLink {
                        range: start..text.len(),
                        target,
                    });
                }
                if document && matches!(n, "w:tbl" | "table:table") {
                    table_depth = table_depth.saturating_sub(1);
                    if table_depth == 0 {
                        paragraphs.push(Paragraph {
                            table: Some(std::mem::take(&mut rows)),
                            ..Default::default()
                        });
                        row_open = false;
                        cell_open = false;
                    }
                } else if table_depth == 1
                    && matches!(n, "w:tc" | "table:table-cell" | "table:covered-table-cell")
                {
                    cell_open = false;
                } else if table_depth == 1 && matches!(n, "w:tr" | "table:table-row") {
                    row_open = false;
                }
                if n == "text:list" && odf {
                    odf_depth = odf_depth.saturating_sub(1);
                }
                if n == "w:numPr" {
                    numbering = false;
                }
                if matches!(n, "w:t" | "a:t") || odf && matches!(n, "text:p" | "text:h") {
                    capture = capture.saturating_sub(1);
                }
                if table_depth > 0 && matches!(n, "w:p" | "text:p" | "text:h") {
                    if cell_open && let Some(cell) = rows.last_mut().and_then(|row| row.last_mut())
                    {
                        cell.push_str(&text);
                    }
                    text.clear();
                } else if matches!(n, "w:p" | "a:p" | "text:p" | "text:h")
                    && !text.trim().is_empty()
                {
                    paragraphs.push(Paragraph {
                        table: None,
                        heading,
                        list_depth,
                        links: std::mem::take(&mut links),
                        styles: std::mem::take(&mut text_styles),
                        text: std::mem::take(&mut text),
                    });
                    heading = 0;
                }
            }
            Event::Text(e) if capture > 0 => {
                let decoded = e.xml10_content();
                text.push_str(&decoded);
                total += decoded.len();
            }
            Event::GeneralRef(e) if capture > 0 => {
                let decoded = e.xml10_content();
                let entity = format!("&{decoded};");
                let value = quick_xml::escape::unescape(&entity)
                    .map_err(|_| "Unsupported Office entity")?;
                text.push_str(&value);
                total += value.len();
            }
            Event::CData(e) if capture > 0 => {
                let decoded = e.xml10_content();
                text.push_str(&decoded);
                total += decoded.len();
            }
            Event::DocType(_) => return Err("Office XML declarations with DTDs are refused".into()),
            Event::Eof => break,
            _ => {}
        }
        if total > TEXT_LIMIT || text.len() > TEXT_LIMIT || paragraphs.len() > 20000 {
            return Err("Office text preview limit reached".into());
        }
    }
    if !text.trim().is_empty() {
        paragraphs.push(Paragraph {
            table: None,
            heading,
            list_depth,
            links,
            styles: text_styles,
            text,
        });
    }
    Ok(Section {
        title,
        paragraphs,
        rows: vec![],
        omitted_rows: 0,
        omitted_cols: 0,
        start_row: 0,
        start_col: 0,
    })
}
// Excel shows fifteen significant digits. Use ordinary decimal notation in
// the same exponent range as JavaScript's Number.toString in the Vue reader.
fn number_text(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0. {
        return "0".into();
    }
    let decimal = format!("{value:.14e}");
    let (mantissa, exponent) = decimal.split_once('e').expect("scientific notation");
    let exponent: i32 = exponent.parse().expect("decimal exponent");
    if (-6..21).contains(&exponent) {
        decimal
            .parse::<f64>()
            .expect("formatted number")
            .to_string()
    } else {
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        format!("{mantissa}e{exponent:+}")
    }
}

fn sheet_cell_text(cell: &calamine::Data, date1904: bool, ods: bool) -> String {
    use calamine::Data;
    match cell {
        Data::DateTime(date) => {
            let serial = date.as_f64();
            let epoch_offset = if date1904 { 24107. } else { 25569. };
            let millis = (serial - epoch_offset) * 86_400_000.;
            if !millis.is_finite() {
                return serial.to_string();
            }
            let Some(utc) = chrono::DateTime::from_timestamp_millis((millis + 0.5).floor() as i64)
            else {
                return serial.to_string();
            };
            let time = utc.format("%H:%M:%S").to_string();
            if (0.0..1.).contains(&serial) {
                time
            } else if time == "00:00:00" {
                utc.format("%Y-%m-%d").to_string()
            } else {
                format!("{} {time}", utc.format("%Y-%m-%d"))
            }
        }
        Data::DateTimeIso(value) if ods => value.replace('T', " "),
        Data::Bool(true) => "TRUE".into(),
        Data::Bool(false) => "FALSE".into(),
        Data::Float(value) => number_text(*value),
        Data::Int(value) => number_text(*value as f64),
        other => other.to_string(),
    }
}
pub(super) fn parse(bytes: &[u8], extension: &str) -> Result<Book, String> {
    let mut book = Book {
        sections: vec![],
        truncated: false,
    };
    if super::is_workbook(extension) {
        let mut workbook = calamine::open_workbook_auto_from_rs(Cursor::new(bytes))
            .map_err(|_| "Cannot decode spreadsheet")?;
        let date1904 = matches!(&workbook, calamine::Sheets::Xlsx(xlsx) if xlsx.has_1904_epoch());
        let names = workbook.sheet_names().to_vec();
        if names.len() > 200 {
            book.truncated = true;
        }
        let mut cells = 0;
        let mut text_bytes = 0;
        let sheet_count = names.len().min(200);
        for name in names.into_iter().take(200) {
            let range = workbook
                .worksheet_range(&name)
                .map_err(|_| "Cannot read spreadsheet sheet")?;
            let (start_row, start_col) = range.start().unwrap_or((0, 0));
            use crate::rich_previews::{MAX_SHEET_COLS, MAX_SHEET_ROWS};
            let (height, width) = range
                .end()
                .map_or((0, 0), |(r, c)| (r as usize + 1, c as usize + 1));
            let mut section = Section {
                title: name,
                paragraphs: vec![],
                rows: vec![],
                start_row: 0,
                start_col: 0,
                omitted_rows: height.saturating_sub(MAX_SHEET_ROWS),
                omitted_cols: width.saturating_sub(MAX_SHEET_COLS),
            };
            // Store blank positions only up to the last displayed value in each row.
            // A sparse sheet beginning at D5 still displays A1 through C4.
            let start_row = start_row as usize;
            let start_col = start_col as usize;
            'rows: for (r, row) in range
                .rows()
                .take(MAX_SHEET_ROWS.saturating_sub(start_row))
                .enumerate()
            {
                for (c, cell) in row
                    .iter()
                    .take(MAX_SHEET_COLS.saturating_sub(start_col))
                    .enumerate()
                {
                    if cell == &calamine::Data::Empty {
                        continue;
                    }
                    let mut value = sheet_cell_text(cell, date1904, extension == "ods");
                    if value.is_empty() {
                        continue;
                    }
                    if value.len() > 4096 {
                        book.truncated = true;
                        value = value.chars().take(1024).collect();
                    }
                    let row_index = start_row + r;
                    let col_index = start_col + c;
                    let prev = section.rows.get(row_index).map_or(0, Vec::len);
                    let added = col_index + 1 - prev;
                    if cells + added > 100000 || text_bytes + value.len() > TEXT_LIMIT {
                        book.truncated = true;
                        break 'rows;
                    }
                    if row_index >= section.rows.len() {
                        section.rows.resize_with(row_index + 1, Vec::new);
                    }
                    let cells_in_row = &mut section.rows[row_index];
                    cells_in_row.resize(col_index, String::new());
                    cells_in_row.push(value);
                    cells += added;
                    text_bytes += cells_in_row[col_index].len();
                }
            }
            book.sections.push(section);
            if cells >= 100000 || text_bytes >= TEXT_LIMIT {
                book.truncated |= book.sections.len() < sheet_count;
                break;
            }
        }
    } else {
        let mut zip = archive(bytes)?;
        let styles = if extension == "docx"
            && zip
                .file_names()
                .any(|name| name.is_ok_and(|n| n == "word/styles.xml"))
        {
            word_headings(&xml(&mut zip, "word/styles.xml")?)?
        } else {
            HashMap::new()
        };
        let word_links = if extension == "docx" {
            relationship_targets(&mut zip, "word/_rels/document.xml.rels", true)?
        } else {
            HashMap::new()
        };
        match extension {
            "docx" => book.sections.push(text_page(
                &xml(&mut zip, "word/document.xml")?,
                "Document".into(),
                false,
                &styles,
                true,
                &word_links,
            )?),
            "odt" => book.sections.push(text_page(
                &xml(&mut zip, "content.xml")?,
                "Document".into(),
                true,
                &styles,
                true,
                &word_links,
            )?),
            "pptx" => {
                let targets =
                    relationship_targets(&mut zip, "ppt/_rels/presentation.xml.rels", false)?;
                let presentation = xml(&mut zip, "ppt/presentation.xml")?;
                let mut reader = Xml::from_str(&presentation);
                loop {
                    match reader.read_event().map_err(|_| "Invalid presentation")? {
                        Event::Empty(e) | Event::Start(e) if e.local_name().as_ref() == "sldId" => {
                            if book.sections.len() == 200 {
                                book.truncated = true;
                                break;
                            }
                            let target = attribute(&e, "r:id")
                                .and_then(|id| targets.get(&id))
                                .ok_or("Missing slide relationship")?;
                            let path = if target.starts_with("/ppt/slides/") {
                                target.trim_start_matches('/').to_string()
                            } else {
                                format!("ppt/{target}")
                            };
                            if !path.starts_with("ppt/slides/")
                                || path.contains("..")
                                || path.contains('\\')
                            {
                                return Err("Unsupported slide path".into());
                            }
                            let title = format!("Slide {}", book.sections.len() + 1);
                            book.sections.push(text_page(
                                &xml(&mut zip, &path)?,
                                title,
                                false,
                                &styles,
                                false,
                                &word_links,
                            )?);
                        }
                        Event::DocType(_) => return Err("DTD refused".into()),
                        Event::Eof => break,
                        _ => {}
                    }
                }
            }
            "odp" => {
                let content = xml(&mut zip, "content.xml")?;
                let mut reader = Xml::from_str(&content);
                let mut start = None;
                let mut title = String::new();
                let mut offset = 0;
                loop {
                    match reader
                        .read_event()
                        .map_err(|_| "Invalid OpenDocument presentation")?
                    {
                        Event::Start(e) | Event::Empty(e)
                            if e.name().as_ref() == "draw:page" && book.sections.len() == 200 =>
                        {
                            book.truncated = true;
                            break;
                        }
                        Event::Empty(e) if e.name().as_ref() == "draw:page" => {
                            let title = attribute(&e, "draw:name")
                                .unwrap_or_else(|| format!("Slide {}", book.sections.len() + 1));
                            book.sections.push(text_page(
                                "",
                                title,
                                true,
                                &styles,
                                false,
                                &word_links,
                            )?);
                        }
                        Event::Start(e) if e.name().as_ref() == "draw:page" => {
                            start = Some(offset);
                            title = attribute(&e, "draw:name")
                                .unwrap_or_else(|| format!("Slide {}", book.sections.len() + 1));
                        }
                        Event::End(e) if e.name().as_ref() == "draw:page" => {
                            if let Some(start) = start.take() {
                                let end = reader.buffer_position() as usize;
                                book.sections.push(text_page(
                                    &content[start..end],
                                    title.clone(),
                                    true,
                                    &styles,
                                    false,
                                    &word_links,
                                )?);
                            }
                        }
                        Event::DocType(_) => return Err("DTD refused".into()),
                        Event::Eof => break,
                        _ => {}
                    }
                    offset = reader.buffer_position() as usize;
                }
            }
            _ => return Err("Unsupported Office format".into()),
        }
    }
    if book.sections.is_empty()
        && !super::is_workbook(extension)
        && !super::is_presentation(extension)
    {
        return Err("No readable Office content found".into());
    }
    book.validate(extension)?;
    Ok(book)
}
