use super::{fixtures::*, *};

fn pending_view() -> (OfficeView, mpsc::Sender<Result<Book, String>>) {
    let (sender, receiver) = mpsc::channel();
    (
        OfficeView {
            bytes: Arc::new(document()),
            extension: "docx".into(),
            book: None,
            pending: Some(receiver),
            cancel: Arc::new(AtomicBool::new(false)),
            selected: 0,
            error: String::new(),
            summary: None,
        },
        sender,
    )
}

#[test]
fn gpui_office_worker_completion_preserves_original_and_stops_repainting() {
    let (mut view, sender) = pending_view();
    let original = view.bytes.clone();
    assert!(view.is_rendering());
    assert!(view.gpui_poll_summary().busy);
    sender
        .send(Ok(parse::parse(&document(), "docx").unwrap()))
        .unwrap();
    view.select_section(usize::MAX);
    let ready = view.gpui_poll_summary();
    assert!(!ready.busy && !view.is_rendering());
    assert_eq!(ready.selected, 0);
    assert_eq!(ready.paragraphs[1].text, "A & B");
    assert!(ready.error.is_empty());
    assert!(Arc::ptr_eq(&ready, &view.gpui_poll_summary()));
    assert!(Arc::ptr_eq(&original, &view.bytes));
}

#[test]
fn disconnected_office_worker_reports_error_without_restarting_forever() {
    let (mut view, sender) = pending_view();
    drop(sender);
    let failed = view.gpui_poll_summary();
    assert!(!failed.busy && !view.is_rendering());
    assert!(failed.error.contains("stopped"));
    assert_eq!(view.gpui_poll_summary().error, failed.error);
    assert!(!view.is_rendering());
}

#[test]
fn gpui_office_sections_and_truncation_survive_worker_delivery() {
    let (mut view, sender) = pending_view();
    let mut book = parse::parse(&spreadsheet(), "xlsx").unwrap();
    let second = parse::parse(&document(), "docx")
        .unwrap()
        .sections
        .remove(0);
    book.sections.push(second);
    book.truncated = true;
    sender.send(Ok(book)).unwrap();
    let sheet = view.gpui_poll_summary();
    assert!(sheet.truncated);
    assert_eq!(sheet.sheet.as_ref().unwrap().rows[0][0], "Original value");
    view.select_section(1);
    let document = view.gpui_poll_summary();
    assert!(!Arc::ptr_eq(&sheet, &document));
    assert!(Arc::ptr_eq(&document, &view.gpui_poll_summary()));
    assert_eq!(document.selected, 1);
    assert!(document.sheet.is_none());
    assert_eq!(document.paragraphs[1].text, "A & B");
}

#[test]
fn document_entities_headings_and_empty_runs() {
    let book = parse::parse(&document(), "docx").unwrap();
    assert_eq!(book.sections[0].paragraphs[0].heading, 1);
    assert_eq!(book.sections[0].paragraphs[1].text, "A & B");
    assert_eq!(column(0), "A");
    assert_eq!(column(25), "Z");
    assert_eq!(column(26), "AA");
}
#[test]
fn spreadsheet_uses_cached_values() {
    for extension in ["xlsx", "xlsm"] {
        let book = parse::parse(&spreadsheet(), extension).unwrap();
        assert_eq!(book.sections[0].title, "Example");
        assert_eq!(book.sections[0].rows[0], ["Original value", "42", "43"]);
    }
}
#[test]
fn odt_text_preview_preserves_structure_and_reports_empty_documents() {
    let directory = tempfile::tempdir().unwrap();
    for (name, bytes, empty) in [
        (
            "structured.odt",
            include_bytes!("../../tests/fixtures/odt/structured.odt").as_slice(),
            false,
        ),
        (
            "empty.odt",
            include_bytes!("../../tests/fixtures/odt/empty.odt").as_slice(),
            true,
        ),
    ] {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        let mut view = OfficeView::open(&path).unwrap();
        view.book = Some(parse::parse(bytes, "odt").unwrap());
        let summary = view.gpui_poll_summary();
        if empty {
            assert!(summary.paragraphs.is_empty());
        } else {
            let ps = &summary.paragraphs;
            assert_eq!(ps.len(), 5);
            assert_eq!((ps[0].heading, ps[0].text.as_str()), (2, "Heading"));
            assert_eq!(ps[1].text, format!("A{}BC", " ".repeat(100)));
            assert_eq!((ps[2].list_depth, ps[2].text.as_str()), (1, "Item"));
            assert_eq!(ps[3].table.as_ref().unwrap()[0], ["Left", "Right"]);
            assert_eq!(ps[4].text, "Site");
            assert_eq!(ps[4].links.len(), 1);
            assert_eq!(ps[4].links[0].range, 0..4);
            assert_eq!(ps[4].links[0].target, "https://example.org/");
        }
        let ctx = egui::Context::default();
        let mut draw = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200., 800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| view.show(ui));
                },
            )
        };
        draw(vec![]);
        let frame = draw(vec![]);
        let labels: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        assert!(!labels.contains(&"Document"));
        if empty {
            assert!(labels.contains(&tr("This document has no text.")));
        } else {
            let pos = frame
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Site" => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap();
            let mut events = vec![egui::Event::PointerMoved(pos)];
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            let result = draw(events);
            assert!(result.platform_output.commands.iter().any(|command| matches!(command, egui::OutputCommand::OpenUrl(url) if url.url == "https://example.org/")));
            for label in ["Heading", "Item", "Left", "Right", "Site"] {
                assert!(labels.contains(&label), "{label} missing in {labels:?}");
            }
        }
    }
}

#[test]
fn word_formatting_matches_reference_ranges_and_compatibility_paint() {
    let bytes = include_bytes!("../../tests/fixtures/docx/formatted.docx");
    let book = parse::parse(bytes, "docx").unwrap();
    let ps = &book.sections[0].paragraphs;
    assert_eq!((ps[0].text.as_str(), ps[0].heading), ("Title", 2));
    assert_eq!((ps[2].list_depth, ps[3].list_depth), (1, 2));
    assert_eq!(ps[4].table.as_ref().unwrap()[0], ["Left", "Right"]);
    let got: Vec<_> = ps[1]
        .runs()
        .map(|(r, s, _)| (&ps[1].text[r], s.bold, s.italic, s.underline))
        .collect();
    let expected = [
        ("Bold", true, false, false),
        ("Italic", false, true, false),
        ("Underlined", false, false, true),
        ("Both", true, true, false),
        ("Plain", false, false, false),
    ];
    assert_eq!(got, expected);
    let highlights: Vec<_> =
        crate::gpui_ui::editor_view::office_highlights(&ps[1], gpui::rgb(0x336699))
            .map(|(range, h)| {
                (
                    &ps[1].text[range],
                    h.font_weight == Some(gpui::FontWeight::BOLD),
                    h.font_style == Some(gpui::FontStyle::Italic),
                    h.underline.is_some(),
                )
            })
            .collect();
    assert_eq!(highlights, expected);
    let ctx = egui::Context::default();
    #[cfg(windows)]
    crate::terminal::configure_fonts(&ctx);
    let draw = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000., 800.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show_paragraphs(ui, ps, &mut |_| {}));
            },
        )
    };
    draw();
    let frame = draw();
    for (label, bold, italic, underline) in expected {
        let t = frame
            .shapes
            .iter()
            .find_map(|p| match &p.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                _ => None,
            })
            .unwrap();
        let format = &t.galley.job.sections[0].format;
        if cfg!(windows) {
            assert_eq!(
                format.font_id.family == egui::FontFamily::Name("Office Bold".into()),
                bold
            );
        }
        assert_eq!(format.italics, italic);
        assert_eq!(format.underline.width > 0., underline);
    }
}

#[test]
fn character_style_and_link_boundaries_are_independent() {
    let xml = r#"<w:document xmlns:w="urn:w" xmlns:r="urn:r"><w:p><w:hyperlink r:id="web"><w:r><w:rPr><w:i/></w:rPr><w:t>été</w:t></w:r><w:r><w:t> ici</w:t></w:r></w:hyperlink><w:r><w:rPr><w:b/></w:rPr><w:t> fin</w:t></w:r></w:p></w:document>"#;
    let book = parse::parse(&archive(&[("word/document.xml",xml),("word/_rels/document.xml.rels",r#"<Relationships><Relationship Id="web" TargetMode="External" Target="https://example.org/"/></Relationships>"#)]), "docx").unwrap();
    let p = &book.sections[0].paragraphs[0];
    let runs: Vec<_> = p
        .runs()
        .map(|(range, s, url)| (&p.text[range], s.bold, s.italic, url))
        .collect();
    assert_eq!(
        runs,
        [
            ("été", false, true, Some("https://example.org/")),
            (" ici", false, false, Some("https://example.org/")),
            (" fin", true, false, None)
        ]
    );
}

#[test]
fn word_links_preserve_run_ranges_and_only_route_external_web_destinations() {
    let bytes = include_bytes!("../../tests/fixtures/docx/links.docx");
    let book = parse::parse(bytes, "docx").unwrap();
    let ps = &book.sections[0].paragraphs;
    assert_eq!(ps[0].text, "Tessel Docs — Local / Missing");
    assert_eq!(ps[0].links.len(), 1);
    let link = &ps[0].links[0];
    assert_eq!(&ps[0].text[link.range.clone()], "Tessel Docs");
    assert_eq!(link.target, "https://example.org/manual?a=1&b=2");
    assert_eq!(ps[1].text, "A‑B\nC");
}
#[test]
fn odt_links_preserve_utf8_offsets_and_block_local_destinations() {
    let xml = r#"<office:document xmlns:office="urn:o" xmlns:text="urn:t" xmlns:xlink="urn:x"><text:p>été <text:a xlink:href="mailto:test@example.org"><text:span>écrire</text:span></text:a> et <text:a xlink:href="file:///private">local</text:a></text:p></office:document>"#;
    let mut book = parse::parse(&archive(&[("content.xml", xml)]), "odt").unwrap();
    let p = &book.sections[0].paragraphs[0];
    assert_eq!(p.text, "été écrire et local");
    assert_eq!(p.links.len(), 1);
    assert_eq!(&p.text[p.links[0].range.clone()], "écrire");
    assert_eq!(p.links[0].target, "mailto:test@example.org");
    assert!(book.validate("odt").is_ok());
    book.sections[0].paragraphs[0].links[0].range.start += 1;
    assert!(book.validate("odt").is_err());
}

#[cfg(all(feature = "visual-test", windows))]
#[gpui::test]
fn odt_click_opens_target_in_gpui_browser(cx: &mut gpui::TestAppContext) {
    check_office_link_click(
        cx,
        "odt",
        include_bytes!("../../tests/fixtures/odt/structured.odt"),
        "office-linked-paragraph-4",
        "https://example.org/",
    );
}

#[cfg(all(feature = "visual-test", windows))]
#[gpui::test]
fn word_click_opens_target_in_gpui_browser(cx: &mut gpui::TestAppContext) {
    check_office_link_click(
        cx,
        "docx",
        include_bytes!("../../tests/fixtures/docx/formatted.docx"),
        "office-linked-paragraph-5",
        "https://example.org/manual?a=1&b=2",
    );
}

#[cfg(all(feature = "visual-test", windows))]
fn check_office_link_click(
    cx: &mut gpui::TestAppContext,
    extension: &str,
    bytes: &[u8],
    selector: &'static str,
    target: &str,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("document.{extension}"));
    std::fs::write(&path, bytes).unwrap();
    let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
    doc.office.as_mut().unwrap().book = Some(parse::parse(bytes, extension).unwrap());
    let window = cx.add_window(|_, cx| {
        let mut root =
            crate::gpui_ui::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.install_editor_input_fixture(vec![doc], 0);
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let bounds = visual.debug_bounds(selector).unwrap();
    let click = gpui::point(bounds.left() + gpui::px(6.), bounds.center().y);
    visual.simulate_click(click, Default::default());
    cx.refresh().unwrap();
    window
        .update(cx, |root, _, _| {
            assert_eq!(
                root.app.gpui_browser_address().map(|(_, address)| address),
                Some(target)
            );
        })
        .unwrap();
}

#[test]
fn open_document_text_and_slides() {
    let content = r#"<office:document xmlns:office="urn:o" xmlns:text="urn:t" xmlns:draw="urn:d"><draw:page draw:name="First"><text:h>Heading</text:h><text:p>A<text:s text:c="2"/>B &amp; C</text:p></draw:page><draw:page draw:name="Second"><text:p>Other slide</text:p></draw:page></office:document>"#;
    let bytes = archive(&[("content.xml", content)]);
    let book = parse::parse(&bytes, "odt").unwrap();
    assert_eq!(book.sections[0].paragraphs[1].text, "A  B & C");
    let book = parse::parse(&bytes, "odp").unwrap();
    assert_eq!(book.sections.len(), 2);
    assert_eq!(book.sections[1].title, "Second");
    assert_eq!(book.sections[1].paragraphs[0].text, "Other slide");
}
#[test]
fn presentation_preserves_relationship_order_and_refuses_escape() {
    let rels = r#"<Relationships><Relationship Id="two" Target="slides/slide2.xml"/><Relationship Id="one" Target="slides/slide1.xml"/></Relationships>"#;
    let pres = r#"<p:presentation xmlns:p="urn:p" xmlns:r="urn:r"><p:sldId r:id="two"/><p:sldId r:id="one"/></p:presentation>"#;
    let slides = |rels| {
        archive(&[
            ("ppt/_rels/presentation.xml.rels", rels),
            ("ppt/presentation.xml", pres),
            (
                "ppt/slides/slide1.xml",
                "<a:p><a:r><a:t>One</a:t></a:r></a:p>",
            ),
            (
                "ppt/slides/slide2.xml",
                "<a:p><a:r><a:t>Two</a:t></a:r></a:p>",
            ),
        ])
    };
    let book = parse::parse(&slides(rels), "pptx").unwrap();
    assert_eq!(book.sections[0].paragraphs[0].text, "Two");
    assert_eq!(book.sections[1].paragraphs[0].text, "One");
    assert!(
        parse::parse(
            &slides(&rels.replace("slides/slide2.xml", "../secret")),
            "pptx"
        )
        .is_err()
    );
}
#[test]
fn damaged_archives_and_entities_are_refused() {
    assert!(parse::parse(b"broken", "docx").is_err());
    for xml in [
        "<!DOCTYPE root SYSTEM 'file:///secret'><w:p><w:t>Hi</w:t></w:p>",
        "<w:p><w:t>&unknown;</w:t></w:p>",
        "<w:p><w:t>unfinished",
    ] {
        assert!(parse::parse(&archive(&[("word/document.xml", xml)]), "docx").is_err());
    }
}

#[test]
fn ods_values_and_repeated_cells() {
    let bytes = archive(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        (
            "META-INF/manifest.xml",
            r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/></manifest:manifest>"#,
        ),
        (
            "content.xml",
            r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="Sheet"><table:table-row><table:table-cell office:value-type="string"><text:p>Hello</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="12" table:number-columns-repeated="2"/></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#,
        ),
    ]);
    let book = parse::parse(&bytes, "ods").unwrap();
    assert_eq!(book.sections[0].rows[0], ["Hello", "12", "12"]);
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn office_workbook_tabs_switch_between_data_and_an_empty_sheet(cx: &mut gpui::TestAppContext) {
    for (extension, bytes) in [
        (
            "xlsx",
            include_bytes!("../../tests/fixtures/workbooks/rows.xlsx").as_slice(),
        ),
        (
            "ods",
            include_bytes!("../../tests/fixtures/workbooks/rows.ods").as_slice(),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("rows.{extension}"));
        std::fs::write(&path, bytes).unwrap();
        let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
        let office = doc.office.as_mut().unwrap();
        office.book = Some(parse::parse(bytes, extension).unwrap());
        let summary = office.gpui_poll_summary();
        assert_eq!(summary.section_titles, ["Data", "Blank"]);
        let sheet = summary.sheet.as_ref().unwrap();
        assert_eq!(sheet.rows.len(), 5000);
        assert_eq!(sheet.rows[4999], ["42", "42"]);
        assert_eq!(sheet.row_number(4999), 5000);
        assert_eq!(sheet.column_title(1), "B");
        assert_eq!(summary.omitted_rows, 3);
        assert_eq!(summary.omitted_cols, 0);
        let window = cx.add_window(|_, cx| {
            let mut root = crate::gpui_ui::TesselGpuiRoot::new_in_dir(
                Some(dir.path().join("state")),
                false,
                cx,
            );
            root.app.install_editor_input_fixture(vec![doc], 0);
            root
        });
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("office-row-limit").is_some());
        let footer = visual.debug_bounds("office-section-tabs").unwrap();
        assert!(visual.debug_bounds("office-empty-sheet").is_none());
        let blank = visual.debug_bounds("office-section-1").unwrap().center();
        visual.simulate_click(blank, Default::default());
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("office-row-limit").is_none());
        let empty = visual.debug_bounds("office-empty-sheet").unwrap();
        assert!(empty.bottom() <= footer.top());
        let first = visual.debug_bounds("office-section-0").unwrap().center();
        visual.simulate_click(first, Default::default());
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("office-empty-sheet").is_none());
        assert_eq!(visual.debug_bounds("office-section-tabs").unwrap(), footer);
        assert!(visual.debug_bounds("office-row-limit").is_some());
    }
}

#[test]
fn workbook_compatibility_footer_switches_real_sheets_and_counts_omitted_rows() {
    let dir = tempfile::tempdir().unwrap();
    for (ext, bytes) in [
        (
            "ods",
            include_bytes!("../../tests/fixtures/workbooks/rows.ods").as_slice(),
        ),
        (
            "xlsx",
            include_bytes!("../../tests/fixtures/workbooks/rows.xlsx").as_slice(),
        ),
    ] {
        let path = dir.path().join(format!("rows.{ext}"));
        std::fs::write(&path, bytes).unwrap();
        let mut view = OfficeView::open(&path).unwrap();
        view.book = Some(parse::parse(bytes, ext).unwrap());
        let ctx = egui::Context::default();
        let mut draw = |click: Option<egui::Pos2>| {
            let mut events = vec![];
            if let Some(pos) = click {
                events.push(egui::Event::PointerMoved(pos));
                for pressed in [true, false] {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                }
            }
            let frame = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200., 800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| view.show(ui));
                },
            );
            frame
                .shapes
                .into_iter()
                .filter_map(|item| match item.shape {
                    egui::Shape::Text(t) => Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().center(),
                    )),
                    _ => None,
                })
                .collect::<std::collections::HashMap<_, _>>()
        };
        draw(None);
        let data = draw(None);
        let french = crate::i18n::is_french();
        let notice = if french {
            "Seules les 5000 premières lignes sont affichées (3 de plus)."
        } else {
            "Only the first 5000 rows are shown (3 more)."
        };
        let blank = data["Blank"];
        assert!(data.contains_key(if french { "Lecture seule" } else { "Read-only" }));
        assert!(blank.y > data["42"].y);
        assert!(data.contains_key(notice));
        draw(Some(blank));
        let empty = draw(None);
        assert!(empty.contains_key(tr("This sheet is empty.")));
        assert!(!empty.contains_key(notice));
        draw(Some(empty["Data"]));
        assert!(draw(None).contains_key(notice));
    }
}

#[test]
fn empty_office_workbooks_have_no_synthetic_section() {
    let (mut view, tx) = pending_view();
    view.extension = "xlsx".into();
    let book = Book {
        sections: vec![],
        truncated: false,
    };
    assert!(book.validate("xlsx").is_ok());
    assert!(book.validate("docx").is_err());
    tx.send(Ok(book)).unwrap();
    let summary = view.gpui_poll_summary();
    assert!(summary.workbook && summary.section_titles.is_empty() && summary.sheet.is_none());
    assert!(!summary.busy && summary.error.is_empty());
}

#[test]
fn office_sparse_sheet_preserves_coordinates_and_counts_omitted_dimensions() {
    let bytes = spreadsheet_with_sheet(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="5"><c r="D5"><v>7</v></c><c r="GR5"><v>200</v></c><c r="GS5"><v>201</v></c></row><row r="5002"><c r="D5002"><v>99</v></c></row></sheetData></worksheet>"#,
    );
    let book = parse::parse(&bytes, "xlsx").unwrap();
    let sheet = &book.sections[0];
    assert_eq!((sheet.start_row, sheet.start_col), (0, 0));
    assert_eq!((sheet.omitted_rows, sheet.omitted_cols), (2, 1));
    assert_eq!(sheet.rows.len(), 5);
    assert!(sheet.rows[..4].iter().all(Vec::is_empty));
    assert_eq!(&sheet.rows[4][..4], ["", "", "", "7"]);
    assert_eq!(sheet.rows[4].len(), 200);
    assert_eq!(sheet.rows[4][199], "200");
}

#[test]
fn office_excel_dates_times_numbers_and_booleans_match_vue() {
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>25569.5</v></c><c r="B1" s="1"><v>0.25</v></c><c r="C1" s="1"><v>25569</v></c><c r="D1"><v>0.30000000000000004</v></c><c r="E1" t="b"><v>1</v></c><c r="F1"><v>0.00000001</v></c><c r="G1" t="b"><v>0</v></c></row></sheetData></worksheet>"#;
    for (date1904, day) in [(false, "1970-01-01"), (true, "1974-01-02")] {
        let book = parse::parse(&styled_spreadsheet(sheet, date1904), "xlsx").unwrap();
        assert_eq!(
            book.sections[0].rows[0],
            [
                format!("{day} 12:00:00"),
                "06:00:00".into(),
                day.into(),
                "0.3".into(),
                "TRUE".into(),
                "1e-8".into(),
                "FALSE".into()
            ]
        );
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn office_presentation_shows_all_slides_in_order_including_blank_pages(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("slides.odp");
    let bytes = archive(&[(
        "content.xml",
        r#"<office:document xmlns:office="urn:o" xmlns:text="urn:t" xmlns:draw="urn:d"><draw:page><text:p>First</text:p></draw:page><draw:page/><draw:page><text:p>Last</text:p></draw:page></office:document>"#,
    )]);
    std::fs::write(&path, &bytes).unwrap();
    let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
    let office = doc.office.as_mut().unwrap();
    office.book = Some(parse::parse(&bytes, "odp").unwrap());
    let summary = office.gpui_poll_summary();
    let slides = summary.slides.as_ref().unwrap();
    assert_eq!(slides.len(), 3);
    assert_eq!(slides[0][0].text, "First");
    assert!(slides[1].is_empty());
    assert_eq!(slides[2][0].text, "Last");
    let window = cx.add_window(|_, cx| {
        let mut root =
            crate::gpui_ui::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.install_editor_input_fixture(vec![doc], 0);
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let first = visual.debug_bounds("office-slide-1").unwrap();
    let blank = visual.debug_bounds("office-slide-2").unwrap();
    let last = visual.debug_bounds("office-slide-3").unwrap();
    assert!(first.bottom() < blank.top() && blank.bottom() < last.top());
    assert!(visual.debug_bounds("office-section-tabs").is_none());
}
#[cfg(feature = "visual-test")]
#[gpui::test]
fn presentation_files_render_blank_pages_and_empty_decks(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    for (filename, bytes, empty) in [
        (
            "ordered.pptx",
            include_bytes!("../../tests/fixtures/slides/ordered.pptx").as_slice(),
            false,
        ),
        (
            "ordered.odp",
            include_bytes!("../../tests/fixtures/slides/ordered.odp").as_slice(),
            false,
        ),
        (
            "empty.pptx",
            include_bytes!("../../tests/fixtures/slides/empty.pptx").as_slice(),
            true,
        ),
        (
            "empty.odp",
            include_bytes!("../../tests/fixtures/slides/empty.odp").as_slice(),
            true,
        ),
    ] {
        let path = dir.path().join(filename);
        std::fs::write(&path, bytes).unwrap();
        let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
        let office = doc.office.as_mut().unwrap();
        office.book = Some(parse::parse(bytes, &office.extension).unwrap());
        let context = egui::Context::default();
        let mut render = || {
            context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000., 800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| office.show(ui));
                },
            )
        };
        render();
        let frame = render();
        let labels: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect();
        if empty {
            assert!(labels.contains(&tr("This presentation has no slide.")));
        } else {
            let expected = [
                ["Slide 1", "Diapositive 1"],
                ["First", "First"],
                ["Slide 2", "Diapositive 2"],
                ["Slide 3", "Diapositive 3"],
                ["Last", "Last"],
            ];
            let positions = expected.map(|names| {
                labels
                    .iter()
                    .position(|label| names.contains(label))
                    .unwrap_or_else(|| panic!("{filename} missing {names:?} in {labels:?}"))
            });
            assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        }
        let view = cx.add_window(|_, cx| {
            let mut root = crate::gpui_ui::TesselGpuiRoot::new_in_dir(
                Some(dir.path().join(filename.replace('.', "-"))),
                false,
                cx,
            );
            root.app.install_editor_input_fixture(vec![doc], 0);
            root
        });
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert_eq!(visual.debug_bounds("office-slides-empty").is_some(), empty);
        assert_eq!(visual.debug_bounds("office-slide-3").is_some(), !empty);
    }
}

#[test]
fn office_presentation_truncates_only_when_another_slide_exists() {
    for (count, expected) in [(0, false), (200, false), (201, true)] {
        let xml = format!(
            "<office:document xmlns:office='urn:o' xmlns:draw='urn:d'>{}</office:document>",
            "<draw:page/>".repeat(count)
        );
        let book = parse::parse(&archive(&[("content.xml", &xml)]), "odp").unwrap();
        assert_eq!(book.sections.len(), count.min(200));
        assert_eq!(book.truncated, expected);
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn office_text_document_loading_empty_and_failed_states_render_separately(
    cx: &mut gpui::TestAppContext,
) {
    for failed in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.odt");
        let bytes = archive(&[("content.xml", "<office:document xmlns:office='urn:o'/>")]);
        std::fs::write(&path, &bytes).unwrap();
        let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
        let (sender, rx) = mpsc::channel();
        doc.office.as_mut().unwrap().pending = Some(rx);
        let window = cx.add_window(|_, cx| {
            let mut root = crate::gpui_ui::TesselGpuiRoot::new_in_dir(
                Some(dir.path().join("state")),
                false,
                cx,
            );
            root.app.install_editor_input_fixture(vec![doc], 0);
            root
        });
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("office-reading").is_some());
        assert!(visual.debug_bounds("office-section-tabs").is_none());
        sender
            .send(if failed {
                Err("cannot decode".into())
            } else {
                parse::parse(&bytes, "odt")
            })
            .unwrap();
        window
            .update(cx, |root, _, cx| {
                assert!(root.app.poll_for_gpui());
                cx.notify();
            })
            .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        assert!(visual.debug_bounds("office-reading").is_none());
        assert_eq!(visual.debug_bounds("office-read-error").is_some(), failed);
        assert_eq!(
            visual.debug_bounds("office-document-empty").is_some(),
            !failed
        );
        if !failed {
            let page = visual.debug_bounds("office-document-page").unwrap();
            assert!(f32::from(page.size.width) > 0. && f32::from(page.size.width) <= 820.);
        }
    }
}

#[test]
fn office_heading_levels_follow_word_styles_and_odf_outlines() {
    let doc = archive(&[
        (
            "word/styles.xml",
            r#"<w:styles xmlns:w="urn:w"><w:style w:styleId="Custom"><w:name w:val="heading 3"/></w:style></w:styles>"#,
        ),
        (
            "word/document.xml",
            r#"<w:document xmlns:w="urn:w"><w:p><w:pStyle w:val="Custom"/><w:t>A</w:t></w:p><w:p><w:pStyle w:val="Titre 2"/><w:t>B</w:t></w:p><w:p><w:pStyle w:val="Title"/><w:t>C</w:t></w:p><w:p><w:pStyle w:val="HeadingBody"/><w:t>D</w:t></w:p></w:document>"#,
        ),
    ]);
    let levels = |book: Book| {
        book.sections[0]
            .paragraphs
            .iter()
            .map(|p| p.heading)
            .collect::<Vec<_>>()
    };
    assert_eq!(levels(parse::parse(&doc, "docx").unwrap()), [3, 2, 1, 0]);
    let odt = archive(&[(
        "content.xml",
        r#"<doc xmlns:text="urn:t"><text:h text:outline-level="4">Four</text:h><text:h text:outline-level="9">Six</text:h><text:p>Body</text:p></doc>"#,
    )]);
    assert_eq!(levels(parse::parse(&odt, "odt").unwrap()), [4, 6, 0]);
}

#[test]
fn office_list_depth_tracks_nested_items_and_resets_for_following_text() {
    let doc = archive(&[(
        "word/document.xml",
        r#"<w:document xmlns:w="urn:w"><w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>First</w:t></w:r></w:p><w:p><w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr><w:r><w:t>Nested</w:t></w:r></w:p><w:p><w:r><w:t>Body</w:t></w:r></w:p></w:document>"#,
    )]);
    let odt = archive(&[(
        "content.xml",
        r#"<doc xmlns:text="urn:t"><text:list><text:list-item><text:p>First</text:p><text:list><text:list-item><text:p>Nested</text:p></text:list-item></text:list></text:list-item></text:list><text:p>Body</text:p></doc>"#,
    )]);
    for (data, extension) in [(doc, "docx"), (odt, "odt")] {
        let book = parse::parse(&data, extension).unwrap();
        assert_eq!(
            book.sections[0]
                .paragraphs
                .iter()
                .map(|p| (p.list_depth, p.text.as_str()))
                .collect::<Vec<_>>(),
            [(1, "First"), (2, "Nested"), (0, "Body")]
        );
    }
}

#[test]
fn office_document_tables_preserve_rows_empty_cells_and_paragraph_order() {
    let doc = archive(&[(
        "word/document.xml",
        r#"<w:document xmlns:w="urn:w"><w:p><w:t>Before</w:t></w:p><w:tbl><w:tr><w:tc><w:p><w:t>A</w:t></w:p><w:p/><w:p><w:t>B</w:t></w:p></w:tc><w:tc/></w:tr><w:tr><w:tc/><w:tc><w:p><w:t>C</w:t></w:p></w:tc></w:tr></w:tbl><w:p><w:t>After</w:t></w:p></w:document>"#,
    )]);
    let odt = archive(&[(
        "content.xml",
        r#"<doc xmlns:text="urn:t" xmlns:table="urn:table"><text:p>Before</text:p><table:table><table:table-row><table:table-cell><text:p>A</text:p><text:p/><text:p>B</text:p></table:table-cell><table:table-cell/></table:table-row><table:table-row><table:covered-table-cell/><table:table-cell><text:p>C</text:p></table:table-cell></table:table-row></table:table><text:p>After</text:p></doc>"#,
    )]);
    for (data, extension) in [(doc, "docx"), (odt, "odt")] {
        let book = parse::parse(&data, extension).unwrap();
        book.validate(extension).unwrap();
        let blocks = &book.sections[0].paragraphs;
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].text, "Before");
        assert_eq!(
            blocks[1].table.as_ref().unwrap(),
            &[["A\n\nB", ""], ["", "C"]]
        );
        assert_eq!(blocks[2].text, "After");
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn office_table_only_document_renders_a_grid(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grid.docx");
    let xml = r#"<w:document xmlns:w="urn:w"><w:tbl><w:tr><w:tc><w:p><w:t>Example</w:t></w:p></w:tc><w:tc/></w:tr></w:tbl></w:document>"#;
    let bytes = archive(&[("word/document.xml", xml)]);
    std::fs::write(&path, &bytes).unwrap();
    let mut doc = crate::files::Document::open(dir.path(), &path).unwrap();
    doc.office.as_mut().unwrap().book = Some(parse::parse(&bytes, "docx").unwrap());
    let window = cx.add_window(|_, cx| {
        let mut root =
            crate::gpui_ui::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.install_editor_input_fixture(vec![doc], 0);
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let table = visual.debug_bounds("office-document-table").unwrap();
    assert!(f32::from(table.size.width) > 0. && f32::from(table.size.height) > 0.);
    assert!(visual.debug_bounds("office-document-empty").is_none());
}
