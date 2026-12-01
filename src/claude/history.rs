use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};

const BLOCK: usize = 64 * 1024;
const MAX_LINE: usize = 32 * 1024 * 1024;
const PAGE_BYTES: u64 = 1024 * 1024;
const UNREADABLE: &str = "Cannot read saved conversation history.";

pub(super) struct Reader {
    file: File,
    // Absolute start of the current buffer. Appended bytes belong to the live session.
    start: u64,
    buffer: Vec<u8>,
    session: String,
}
pub(super) struct Message {
    pub group: Option<String>,
    pub role: &'static str,
    pub text: String,
    pub images: Vec<Value>,
}
pub(super) struct Page {
    pub reader: Reader,
    pub newest_first: Vec<Message>,
}
impl Reader {
    pub fn new(file: File, session: String) -> Result<Self, String> {
        let start = file.metadata().map_err(|_| UNREADABLE)?.len();
        Ok(Self {
            file,
            start,
            buffer: Vec::new(),
            session,
        })
    }
    fn position(&self) -> u64 {
        self.start + self.buffer.len() as u64
    }
    pub fn has_older(&self) -> bool {
        self.position() != 0
    }
    fn previous_line(&mut self) -> Result<Vec<u8>, String> {
        let mut pieces = Vec::new();
        let mut length = 0usize;
        loop {
            if self.buffer.is_empty() {
                if self.start == 0 {
                    break;
                }
                let amount = self.start.min(BLOCK as u64) as usize;
                self.start -= amount as u64;
                self.file
                    .seek(SeekFrom::Start(self.start))
                    .map_err(|_| UNREADABLE)?;
                self.buffer.resize(amount, 0);
                self.file
                    .read_exact(&mut self.buffer)
                    .map_err(|_| UNREADABLE)?;
            }
            let newline = self.buffer.iter().rposition(|b| *b == b'\n');
            let offset = newline.map_or(0, |n| n + 1);
            let bytes = &self.buffer[offset..];
            length = length.saturating_add(bytes.len());
            if length <= MAX_LINE {
                pieces.push(bytes.to_vec());
            } else {
                pieces.clear();
            }
            self.buffer.truncate(newline.unwrap_or(0));
            if newline.is_some() {
                break;
            }
        }
        let mut line = Vec::with_capacity(if length > MAX_LINE { 0 } else { length });
        for piece in pieces.into_iter().rev() {
            line.extend(piece);
        }
        Ok(line)
    }
    pub fn page(mut self) -> Result<Page, String> {
        let end = self.position();
        let mut newest_first = Vec::new();
        while self.has_older() && newest_first.len() < 40 && end - self.position() < PAGE_BYTES {
            if let Ok(record) = serde_json::from_slice(&self.previous_line()?) {
                let messages = messages(record, &self.session);
                newest_first.extend(messages.into_iter().rev());
            }
        }
        Ok(Page {
            reader: self,
            newest_first,
        })
    }
}

fn blocks(content: Value) -> Vec<Value> {
    match content {
        Value::Array(parts) => parts,
        Value::String(text) => vec![serde_json::json!({"type":"text","text":text})],
        _ => Vec::new(),
    }
}
fn messages(mut record: Value, session: &str) -> Vec<Message> {
    if record["isSidechain"] == true || record["sessionId"].as_str().is_some_and(|id| id != session)
    {
        return Vec::new();
    }
    let user = match record["type"].as_str() {
        Some("user") => true,
        Some("assistant") => false,
        _ => return Vec::new(),
    };
    let meta = ["isMeta", "isSynthetic", "isCompactSummary"]
        .iter()
        .any(|k| record[*k] == true);
    let group = record["message"]["id"]
        .as_str()
        .or_else(|| record["uuid"].as_str())
        .filter(|key| key.len() <= 512)
        .map(str::to_owned);
    let Some(content) = record.get_mut("message").and_then(|m| m.get_mut("content")) else {
        return Vec::new();
    };
    let parts = blocks(content.take());
    let mut text = Vec::new();
    let mut images = Vec::new();
    let mut rows = Vec::new();
    let single_result = parts.iter().filter(|p| p["type"] == "tool_result").count() == 1;
    for mut part in parts {
        match part["type"].as_str() {
            Some("text" | "thinking") if !user => {
                let thinking = part["type"] == "thinking";
                if let Some(body) = part[if thinking { "thinking" } else { "text" }]
                    .as_str()
                    .filter(|s| !s.is_empty())
                {
                    rows.push(Message {
                        group: group.clone(),
                        role: if thinking { "Thinking" } else { "Claude" },
                        text: super::bounded(body),
                        images: Vec::new(),
                    });
                }
            }
            Some("text") if !user || !meta => {
                if let Some(value) = part["text"].as_str() {
                    text.push(value.to_owned());
                }
            }
            Some("image") if !meta => images.push(part),
            Some("tool_result") if user => {
                let content = blocks(part["content"].take());
                let mut body = super::image_message_text(&content);
                if part["is_error"] == true {
                    body = format!("{} {body}", crate::i18n::tr("Failed"));
                }
                let mut attached: Vec<_> = content
                    .into_iter()
                    .filter(|p| p["type"] == "image")
                    .collect();
                if single_result
                    && attached.is_empty()
                    && record["toolUseResult"]["type"] == "image"
                {
                    let file = &record["toolUseResult"]["file"];
                    if let Some(data) = file["base64"].as_str() {
                        attached.push(
                            serde_json::json!({"type":"image","data":data,"mimeType":file["type"]}),
                        );
                    }
                }
                rows.push(Message {
                    group: None,
                    role: "Tool",
                    text: body,
                    images: attached,
                });
            }
            Some("tool_use") if !user => {
                if let Some(name) = part["name"].as_str() {
                    rows.push(Message {
                        group: None,
                        role: "Tool",
                        text: super::bounded(name),
                        images: Vec::new(),
                    });
                }
            }
            _ => {}
        }
    }
    let body = text.join("\n");
    if !body.is_empty() || !images.is_empty() {
        let trimmed = body.trim_start();
        if !user
            || (!trimmed.starts_with("<local-command-")
                && !trimmed.starts_with("[Request interrupted by user")
                && record["interruptedMessageId"]
                    .as_str()
                    .unwrap_or("")
                    .is_empty())
        {
            rows.push(Message {
                group: None,
                role: if user { "You" } else { "Claude" },
                text: super::bounded(&body),
                images,
            });
        }
    }
    rows
}
