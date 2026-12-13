//! Sinks: AnkiConnect (Push) and the `.apkg` writer (Export).

pub mod ankiconnect;
pub mod apkg;

use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct PushResult {
    pub card_id: i64,
    pub ok: bool,
    pub anki_note_id: Option<i64>,
    pub error: Option<String>,
}

impl PushResult {
    pub fn ok(card_id: i64, anki_note_id: Option<i64>) -> Self {
        Self {
            card_id,
            ok: true,
            anki_note_id,
            error: None,
        }
    }

    pub fn failed(card_id: i64, error: String) -> Self {
        Self {
            card_id,
            ok: false,
            anki_note_id: None,
            error: Some(error),
        }
    }
}

/// Card row helpers (`c["k"]`, `c.get("k") or ""`).
pub(crate) fn field<'a>(c: &'a Map<String, Value>, k: &str) -> &'a str {
    c.get(k).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn card_id(c: &Map<String, Value>) -> i64 {
    c.get("id").and_then(Value::as_i64).unwrap_or(0)
}

pub(crate) fn tags(c: &Map<String, Value>) -> Vec<String> {
    c.get("tags")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `Path(name).name`: the last path component.
pub(crate) fn base_name(name: &str) -> String {
    std::path::Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
