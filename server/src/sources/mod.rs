//! Source adapters: fetch source notes from Readwise (Kindle), Zotero and Google Sheets.

pub mod gsheets;
pub mod readwise;
pub mod zotero;

use async_trait::async_trait;
use serde_json::Value;

use crate::models::SourceNoteIn;

#[derive(Debug, Default, Clone)]
pub struct FetchResult {
    pub notes: Vec<SourceNoteIn>,
    /// New `updated_after` cursor (`None` = no cursor concept).
    pub cursor: Option<String>,
}

/// A human-readable source failure (Python: any exception's `str(e)`).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct SourceError(pub String);

impl From<String> for SourceError {
    fn from(s: String) -> Self {
        Self(s)
    }
}

#[async_trait]
pub trait SourceAdapter: Send + Sync {
    fn name(&self) -> &str;

    async fn fetch(&self, updated_after: Option<&str>) -> Result<FetchResult, SourceError>;

    /// Raw, unfiltered JSON for a few recent items.
    async fn inspect(&self, limit: usize) -> Result<Vec<Value>, SourceError>;

    async fn health(&self) -> (bool, String);
}

/// Python `str(value)` for JSON scalars (ids, names).
pub(crate) fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        other => other.to_string(),
    }
}

/// `d.get(k) or ""` → owned string (non-strings are falsy-checked then stringified).
pub(crate) fn get_str(d: &Value, k: &str) -> String {
    match d.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(v) if crate::py::truthy(v) => py_str(v),
        _ => String::new(),
    }
}

/// `x or None` for strings.
pub(crate) fn non_empty(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}
