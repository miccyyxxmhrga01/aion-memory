use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use serde_json::Value;
use zip::ZipArchive;

use crate::notes::{MemoryError, Result};

pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 200;
const MAX_XML_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ImportEntry {
    pub source: String,
    pub text: String,
}

/// Preview user-selected document or chat export bytes locally.
/// Nothing is saved until the user explicitly approves one fact.
pub fn preview_file(path: &Path) -> Result<Vec<ImportEntry>> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(MemoryError::Format("Select a plain file.".into()));
    }
    if meta.len() == 0 || meta.len() > MAX_BYTES as u64 {
        return Err(MemoryError::Format(
            "Choose a non-empty file up to 4 MiB.".into(),
        ));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let bytes = fs::read(path)?;
    let mut entries = match ext.as_str() {
        "txt" | "csv" => split_paragraphs("Text", &String::from_utf8_lossy(&bytes)),
        "md" => split_paragraphs("Markdown", &String::from_utf8_lossy(&bytes)),
        "docx" => {
            let text = extract_docx_text(&bytes)?;
            split_paragraphs("DOCX", &text)
        }
        "json" => parse_chat_json(&bytes)?,
        _ => {
            return Err(MemoryError::Format(
                "Choose a TXT, MD, JSON, CSV or DOCX file.".into(),
            ))
        }
    };
    entries.truncate(MAX_ENTRIES);
    Ok(entries)
}

pub(crate) fn extract_docx_text(bytes: &[u8]) -> Result<String> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor)
        .map_err(|_| MemoryError::Format("Invalid DOCX archive.".into()))?;
    let mut entry = archive
        .by_name("word/document.xml")
        .map_err(|_| MemoryError::Format("Missing word/document.xml in DOCX.".into()))?;
    if entry.size() > MAX_XML_BYTES {
        return Err(MemoryError::Format(
            "Choose a DOCX with up to 8 MiB of document XML.".into(),
        ));
    }
    let mut xml = String::new();
    entry
        .by_ref()
        .take(MAX_XML_BYTES + 1)
        .read_to_string(&mut xml)
        .map_err(|_| MemoryError::Format("Could not read DOCX XML text.".into()))?;
    Ok(strip_docx_xml(&xml))
}

fn strip_docx_xml(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 4);
    let mut in_tag = false;
    let mut tag = String::new();
    let mut cur = String::new();
    for ch in xml.chars() {
        if ch == '<' {
            in_tag = true;
            tag.clear();
        } else if ch == '>' && in_tag {
            in_tag = false;
            let name = tag
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/');
            if name.ends_with(":tab") || name == "tab" || name.ends_with(":br") || name == "br" {
                cur.push(' ');
            } else if name == "/w:p" || name == "/p" {
                let line = decode_xml_entities(&cur).trim().to_string();
                if !line.is_empty() {
                    out.push_str(&line);
                    out.push_str("\n\n");
                }
                cur.clear();
            }
        } else if in_tag {
            tag.push(ch);
        } else {
            cur.push(ch);
        }
    }
    let tail = decode_xml_entities(&cur).trim().to_string();
    if !tail.is_empty() {
        out.push_str(&tail);
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn split_paragraphs(source: &str, raw: &str) -> Vec<ImportEntry> {
    let norm = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    for block in norm.split("\n\n") {
        let line = block.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() < 8 {
            continue;
        }
        let clipped: String = line.chars().take(600).collect();
        out.push(ImportEntry {
            source: source.to_string(),
            text: clipped,
        });
        if out.len() >= MAX_ENTRIES {
            break;
        }
    }
    out
}

pub(crate) fn extract_chatgpt_branch(chat: &Value) -> Vec<Value> {
    let Some(mapping) = chat.get("mapping").and_then(|m| m.as_object()) else {
        return Vec::new();
    };
    if let Some(current_node) = chat.get("current_node").and_then(|c| c.as_str()) {
        let mut branch = Vec::new();
        let mut seen = BTreeSet::new();
        let mut key = Some(current_node);
        while let Some(k) = key {
            if !seen.insert(k.to_string()) {
                break;
            }
            let Some(node) = mapping.get(k) else {
                break;
            };
            if let Some(msg) = node.get("message") {
                if !msg.is_null() {
                    branch.push(msg.clone());
                }
            }
            key = node.get("parent").and_then(|p| p.as_str());
        }
        branch.reverse();
        return branch;
    }
    mapping
        .values()
        .filter_map(|node| node.get("message").filter(|m| !m.is_null()).cloned())
        .collect()
}

pub(crate) fn visible_message_text(msg: &Value) -> String {
    if let Some(meta) = msg.get("metadata") {
        if meta
            .get("is_visually_hidden_from_conversation")
            .and_then(|v| v.as_bool())
            == Some(true)
        {
            return String::new();
        }
    }
    if msg.get("channel").and_then(|c| c.as_str()) == Some("analysis") {
        return String::new();
    }
    let data = msg
        .get("text")
        .or_else(|| msg.get("content"))
        .or_else(|| msg.get("parts"))
        .or_else(|| msg.get("value"));
    let Some(data) = data else {
        return String::new();
    };
    match data {
        Value::String(s) => s.trim().to_string(),
        Value::Object(obj) => {
            if let Some(ct) = obj.get("content_type").and_then(|v| v.as_str()) {
                if ct != "text" && ct != "multimodal_text" {
                    return String::new();
                }
            }
            if let Some(parts) = obj.get("parts").and_then(|p| p.as_array()) {
                return parts
                    .iter()
                    .filter_map(|p| match p {
                        Value::String(s) => Some(s.as_str()),
                        Value::Object(o) if o.get("type").and_then(|t| t.as_str()) == Some("text") => {
                            o.get("text").and_then(|t| t.as_str())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_string();
            }
            obj.get("text")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        }
        Value::Array(arr) => arr
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.as_str()),
                Value::Object(o) => o.get("text").and_then(|t| t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

pub(crate) fn message_role(msg: &Value) -> String {
    let raw = msg
        .get("author")
        .and_then(|a| a.get("role"))
        .or_else(|| msg.get("sender"))
        .or_else(|| msg.get("role"))
        .and_then(|r| r.as_str())
        .unwrap_or("other")
        .to_lowercase();
    match raw.as_str() {
        "user" | "human" => "user".to_string(),
        "assistant" | "ai" | "model" | "bot" => "assistant".to_string(),
        _ => "other".to_string(),
    }
}

fn parse_chat_json(bytes: &[u8]) -> Result<Vec<ImportEntry>> {
    let val: Value = serde_json::from_slice(bytes)
        .map_err(|_| MemoryError::Format("Invalid JSON export file.".into()))?;
    let chats: Vec<&Value> = match &val {
        Value::Array(arr) => arr.iter().collect(),
        obj => vec![obj],
    };
    let mut entries = Vec::new();
    for chat in chats {
        if !chat.is_object() {
            continue;
        }
        let (provider, messages): (&str, Vec<Value>) = if chat.get("mapping").is_some() {
            ("ChatGPT", extract_chatgpt_branch(chat))
        } else if let Some(arr) = chat.get("chat_messages").and_then(|v| v.as_array()) {
            ("Claude", arr.clone())
        } else if let Some(arr) = chat
            .get("messages")
            .or_else(|| chat.get("contents"))
            .or_else(|| chat.get("conversations"))
            .and_then(|v| v.as_array())
        {
            ("JSON", arr.clone())
        } else {
            ("JSON", vec![chat.clone()])
        };
        for msg in messages {
            let text = visible_message_text(&msg);
            if text.chars().count() < 8 {
                continue;
            }
            let role = message_role(&msg);
            let clipped: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(600).collect();
            entries.push(ImportEntry {
                source: format!("{provider} · {role}"),
                text: clipped,
            });
            if entries.len() >= MAX_ENTRIES {
                return Ok(entries);
            }
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn previews_markdown_chatgpt_json_and_docx() {
        let dir = tempfile::tempdir().unwrap();

        let md = dir.path().join("notes.md");
        fs::write(&md, "# Heading\n\nThis is a durable note paragraph.\n\nSecond paragraph here.\n").unwrap();
        let entries = preview_file(&md).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].source, "Markdown");

        let chat = dir.path().join("chat.json");
        fs::write(
            &chat,
            r#"{"mapping":{"1":{"parent":null,"message":{"author":{"role":"user"},"content":{"content_type":"text","parts":["How should we build Aion?"]}}},"2":{"parent":"1","message":{"author":{"role":"assistant"},"content":{"content_type":"text","parts":["Build Aion in native Rust with low RAM."]}}}},"current_node":"2"}"#,
        )
        .unwrap();
        let chat_entries = preview_file(&chat).unwrap();
        assert_eq!(chat_entries.len(), 2);
        assert_eq!(chat_entries[0].source, "ChatGPT · user");
        assert!(chat_entries[1].text.contains("native Rust"));

        let docx = dir.path().join("sample.docx");
        {
            let file = fs::File::create(&docx).unwrap();
            let mut z = zip::ZipWriter::new(file);
            z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(br#"<w:document><w:body><w:p><w:r><w:t>Hello &amp; welcome to Aion DOCX.</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
            z.finish().unwrap();
        }
        let docx_entries = preview_file(&docx).unwrap();
        assert_eq!(docx_entries.len(), 1);
        assert_eq!(docx_entries[0].text, "Hello & welcome to Aion DOCX.");
    }
}
