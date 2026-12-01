//! Native readable document view: no browser, script execution or resource fetching.
use eframe::egui;
use std::path::{Path, PathBuf};
pub type ReadableBlock = (bool, Vec<(String, Option<String>)>);

#[derive(Default, Debug)]
pub struct Block {
    heading: bool,
    spans: Vec<(String, Option<String>)>,
}
#[derive(Default, Debug)]
pub struct Preview {
    blocks: Vec<Block>,
    images: std::collections::BTreeMap<(usize, usize), String>,
}
impl Preview {
    pub fn parse(source: &str, markdown: bool) -> Self {
        let limit = if markdown {
            crate::rich_previews::MARKDOWN_PROMPT_MAX
        } else {
            crate::files::MAX_TEXT
        };
        if source.len() > limit {
            return Self {
                images: Default::default(),
                blocks: vec![Block {
                    heading: false,
                    spans: vec![(
                        format!(
                            "Readable preview limit is {} MiB. Use Source to view the full document.",
                            limit / (1024 * 1024)
                        ),
                        None,
                    )],
                }],
            };
        }
        let mut html = String::new();
        if markdown {
            pulldown_cmark::html::push_html(
                &mut html,
                pulldown_cmark::Parser::new_ext(
                    source,
                    pulldown_cmark::Options::ENABLE_TABLES
                        | pulldown_cmark::Options::ENABLE_STRIKETHROUGH,
                ),
            );
        }
        let doc = scraper::Html::parse_document(if markdown { &html } else { source });
        let mut blocks = Vec::<Block>::new();
        let mut previous = None;
        let mut images = std::collections::BTreeMap::new();
        for node in doc.tree.root().descendants() {
            let image = node
                .value()
                .as_element()
                .filter(|el| markdown && el.name() == "img");
            let text = if let Some(image) = image {
                image.attr("alt").unwrap_or("")
            } else if let Some(text) = node.value().as_text().filter(|s| !s.trim().is_empty()) {
                text
            } else {
                continue;
            };
            let parents: Vec<_> = node
                .ancestors()
                .take(130)
                .filter_map(scraper::ElementRef::wrap)
                .collect();
            if parents.len() > 128 || blocks.len() > 2000 {
                return Self {
                    images: Default::default(),
                    blocks: vec![Block {
                        heading: false,
                        spans: vec![(
                            "Document is too complex for readable preview. Use Source.".into(),
                            None,
                        )],
                    }],
                };
            }
            if parents.iter().any(|e| {
                matches!(
                    e.value().name(),
                    "head"
                        | "script"
                        | "style"
                        | "template"
                        | "noscript"
                        | "iframe"
                        | "object"
                        | "svg"
                )
            }) {
                continue;
            }
            let block = parents.iter().find(|e| {
                matches!(
                    e.value().name(),
                    "p" | "li"
                        | "div"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "pre"
                        | "blockquote"
                )
            });
            let id = block.map(|e| e.id());
            if blocks.is_empty() || id != previous {
                blocks.push(Block {
                    heading: block.is_some_and(|e| {
                        matches!(e.value().name(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                    }),
                    spans: vec![],
                });
                previous = id;
            }
            let link = parents
                .iter()
                .find(|e| e.value().name() == "a")
                .and_then(|e| e.value().attr("href"))
                .map(str::to_string);
            if let Some(src) = image.and_then(|el| el.attr("src")) {
                images.insert(
                    (blocks.len() - 1, blocks.last().unwrap().spans.len()),
                    src.to_owned(),
                );
            }
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            blocks.last_mut().unwrap().spans.push((text, link));
        }
        Self { blocks, images }
    }
    pub fn image_source(&self, block: usize, span: usize) -> Option<&str> {
        self.images.get(&(block, span)).map(String::as_str)
    }
    pub fn image_sources(&self) -> impl Iterator<Item = &String> {
        self.images.values()
    }
    pub fn blocks(&self) -> Vec<ReadableBlock> {
        self.blocks
            .iter()
            .map(|b| (b.heading, b.spans.clone()))
            .collect()
    }
    pub fn plain(&self) -> String {
        self.blocks
            .iter()
            .map(|b| {
                b.spans
                    .iter()
                    .map(|s| s.0.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }
    pub fn show(&self, ui: &mut egui::Ui) -> Option<String> {
        self.show_with_images(ui, |_, _, _| None)
    }
    pub fn show_with_images(
        &self,
        ui: &mut egui::Ui,
        mut image: impl FnMut(&mut egui::Ui, &str, &str) -> Option<egui::Response>,
    ) -> Option<String> {
        let mut clicked = None;
        for (b, block) in self.blocks.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                for (i, (text, href)) in block.spans.iter().enumerate() {
                    if let Some(src) = self.image_source(b, i)
                        && let Some(response) = image(ui, src, text)
                    {
                        if response.clicked()
                            && let Some(href) = href
                        {
                            clicked = Some(href.clone());
                        }
                        continue;
                    }
                    let mut rich = egui::RichText::new(text);
                    if block.heading {
                        rich = rich.heading().strong();
                    }
                    if let Some(href) = href {
                        let response = ui.link(rich).on_hover_text(href);
                        if response.clicked() {
                            clicked = Some(href.clone());
                        }
                        response.context_menu(|ui| {
                            if ui.button("Open link in another tab").clicked() {
                                clicked = Some(href.clone());
                                ui.close();
                            }
                            if ui.button("Copy link").clicked() {
                                ui.ctx().copy_text(href.clone());
                                ui.close();
                            }
                        });
                    } else {
                        ui.add(egui::Label::new(rich).selectable(true));
                    }
                }
            });
            ui.add_space(8.0);
        }
        clicked
    }
}
/// Extract body text using the same line and table boundaries as HtmlView.vue.
pub fn html_plain_text(source: &str) -> String {
    let doc = scraper::Html::parse_document(source);
    let Some(body) = doc
        .root_element()
        .child_elements()
        .find(|e| e.value().name() == "body")
    else {
        return String::new();
    };
    let mut text = String::new();
    let mut node = *body;
    loop {
        let tag = node.value().as_element().map(|e| e.name());
        let skip = matches!(
            tag,
            Some("script" | "style" | "iframe" | "template" | "noscript" | "noembed" | "noframes")
        );
        if !skip {
            if let Some(value) = node.value().as_text() {
                text.push_str(value);
            } else if tag == Some("br") {
                text.push('\n');
            }
            if let Some(child) = node.first_child() {
                node = child;
                continue;
            }
        }
        // Walk back out of each completed element, without recursing on document depth.
        loop {
            if node.id() == body.id() {
                static SPACES: std::sync::LazyLock<regex::Regex> =
                    std::sync::LazyLock::new(|| regex::Regex::new(r"[ \t]+\n").unwrap());
                static BREAKS: std::sync::LazyLock<regex::Regex> =
                    std::sync::LazyLock::new(|| regex::Regex::new(r"\n{3,}").unwrap());
                return BREAKS
                    .replace_all(&SPACES.replace_all(&text, "\n"), "\n\n")
                    .trim()
                    .to_owned();
            }
            match node.value().as_element().map(|e| e.name()) {
                Some(
                    "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "tr" | "section"
                    | "article" | "pre",
                ) => text.push('\n'),
                Some("td" | "th") => text.push('\t'),
                _ => {}
            }
            if let Some(next) = node.next_sibling() {
                node = next;
                break;
            }
            node = node.parent().expect("all body descendants have parents");
        }
    }
}
pub enum Link {
    File(PathBuf),
    Web(String),
}
pub fn resolve(root: &Path, source: &Path, href: &str) -> Result<Link, String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('?') {
        return Err("The link has no document path".into());
    }
    if href.starts_with('#') {
        return Err("Anchor navigation is not implemented yet".into());
    }
    let base = url::Url::from_file_path(source).map_err(|_| "Invalid document location")?;
    // The readable renderer receives raw hrefs, like Vue's resolveFrom.
    // WebView2 has already resolved its project-origin links before dispatch.
    let relative;
    let href = if let Some(rest) = href.strip_prefix(['/', '\\']) {
        if rest.starts_with(['/', '\\']) {
            return Err("Network paths are not allowed in document previews".into());
        }
        relative = format!("./{rest}");
        relative.as_str()
    } else {
        href
    };
    let mut url = base.join(href).map_err(|_| "Invalid document link")?;
    match url.scheme() {
        "https" | "http" if url.username().is_empty() && url.password().is_none() => {
            Ok(Link::Web(url.into()))
        }
        "file" if url.host_str().is_none_or(|h| h == "localhost") => {
            url.set_fragment(None);
            url.set_query(None);
            let path = url.to_file_path().map_err(|_| "Invalid local file link")?;
            Ok(Link::File(crate::files::confined(root, &path)?))
        }
        _ => Err("This link type is not allowed in document previews".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn html_plain_text_preserves_inline_spacing_table_columns_and_breaks() {
        let html = "<title>Hidden</title><p>A<b>B</b>  C &amp; D<br>Line</p><table><tr><th>One</th><th>Two</th></tr><tr><td>3</td><td>4</td></tr></table><script>hidden()</script><style>body{}</style><pre>  End</pre>";
        assert_eq!(
            html_plain_text(html),
            "AB  C & D\nLine\nOne\tTwo\n3\t4\n  End"
        );
    }
    #[test]
    fn readable_content_never_includes_scripts_or_loads_resources() {
        let preview = Preview::parse(
            r#"<h1>Title</h1><p>Hello <b>world</b> &amp; friends</p><script>secret()</script><style>@import 'https://evil'</style><img src='https://evil/a'><a href='next.html'>Next</a>"#,
            false,
        );
        assert_eq!(preview.plain(), "Title\n\nHello world & friends\n\nNext");
        let md = Preview::parse("# Title\n\n[Next](next.html)", true);
        assert_eq!(md.plain(), "Title\n\nNext");
    }
    #[test]
    fn readable_preview_resolves_single_slash_links_from_the_document_folder() {
        let project = tempfile::tempdir().unwrap();
        let folder = project.path().join("reports");
        std::fs::create_dir(&folder).unwrap();
        let index = folder.join("index.html");
        let target = folder.join("result 1.pdf");
        std::fs::write(&index, "").unwrap();
        std::fs::write(&target, "").unwrap();
        std::fs::write(project.path().join("result 1.pdf"), "different file").unwrap();
        for href in ["/result%201.pdf?download=1#page=2", r"\result%201.pdf"] {
            let Ok(Link::File(found)) = resolve(project.path(), &index, href) else {
                panic!("expected a local document for {href}");
            };
            assert_eq!(found, target.canonicalize().unwrap());
        }
        for href in [
            "",
            " ",
            "?download=1",
            "//server/share",
            r"/\server/share",
            r"\/server/share",
        ] {
            assert!(resolve(project.path(), &index, href).is_err(), "{href}");
        }
    }
    #[test]
    fn links_stay_in_project_and_deny_native_or_network_paths() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("index.html");
        let target = dir.path().join("next file.html");
        std::fs::write(&source, "").unwrap();
        std::fs::write(&target, "").unwrap();
        let source = source.canonicalize().unwrap();
        assert!(matches!(
            resolve(dir.path(), &source, "next%20file.html"),
            Ok(Link::File(_))
        ));
        for href in [
            "javascript:alert(1)",
            "file://server/share/secret",
            "//server/share/secret",
            "../outside",
            "data:text/html,hi",
        ] {
            assert!(resolve(dir.path(), &source, href).is_err(), "{href}");
        }
    }
}
