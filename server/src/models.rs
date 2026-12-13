//! Data shapes (`models.py`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Label used on cards / tags: Source -> kind.
pub fn source_kind(source: &str) -> &str {
    match source {
        "readwise" => "kindle",
        "zotero" => "zotero",
        "gsheets" => "sheets",
        other => other,
    }
}

pub mod note_status {
    pub const PENDING: &str = "pending";
    pub const GENERATED: &str = "generated";
    pub const UNSUPPORTED: &str = "unsupported";
    pub const REJECTED: &str = "rejected";
    pub const DONE: &str = "done";
}

pub mod card_status {
    pub const GENERATED: &str = "generated";
    pub const APPROVED: &str = "approved";
    pub const EXPORTED: &str = "exported";
    pub const SENT: &str = "sent";
    pub const FAILED: &str = "failed";
    pub const REJECTED: &str = "rejected";
}

pub mod card_kind {
    pub const INITIAL: &str = "initial";
    pub const ANOTHER_MEANING: &str = "another_meaning";
    pub const NEW_FORM: &str = "new_form";
}

/// A Source note as fetched from a Source, before it is stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceNoteIn {
    pub source: String,
    pub source_id: String,
    pub text: String,
    #[serde(default)]
    pub instruction: Option<String>,
    #[serde(default)]
    pub language_hint: Option<String>,
    #[serde(default)]
    pub book_title: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub source_updated_at: Option<String>,
    #[serde(default = "empty_object")]
    pub raw: Value,
}

fn empty_object() -> Value {
    Value::Object(Default::default())
}

impl SourceNoteIn {
    pub fn new(source: &str, source_id: &str, text: &str) -> Self {
        Self {
            source: source.into(),
            source_id: source_id.into(),
            text: text.into(),
            instruction: None,
            language_hint: None,
            book_title: None,
            author: None,
            source_updated_at: None,
            raw: empty_object(),
        }
    }

    pub fn id(&self) -> String {
        format!("{}:{}", self.source, self.source_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    #[serde(rename = "m")]
    M,
    #[serde(rename = "f")]
    F,
    #[serde(rename = "n")]
    N,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Article {
    #[serde(rename = "le")]
    Le,
    #[serde(rename = "la")]
    La,
    #[serde(rename = "l'")]
    LApos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grammar {
    #[serde(default)]
    pub gender: Option<Gender>,
    #[serde(default)]
    pub article: Option<Article>,
    #[serde(default)]
    pub aspect_pair: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contraction {
    pub form: String,
    pub parts: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailWord {
    pub form: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub note_ru: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Construction {
    pub explanation_ru: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Etymology {
    pub text_ru: String,
    pub confidence: Confidence,
}

/// Per-language learning notes about the sentence (rendered into NOTE by `generator::note`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Details {
    #[serde(default)]
    pub contractions: Vec<Contraction>,
    #[serde(default)]
    pub words: Vec<DetailWord>,
    #[serde(default)]
    pub construction: Option<Construction>,
    #[serde(default)]
    pub etymology: Option<Etymology>,
}

impl Details {
    pub fn is_empty(&self) -> bool {
        self.contractions.is_empty()
            && self.words.is_empty()
            && self.construction.is_none()
            && self.etymology.is_none()
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// Schema the LLM must return (see `generator::schema`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedCard {
    pub language: String,
    pub language_confidence: Confidence,
    pub language_reason: String,
    pub expression: String,
    pub form_used: String,
    pub is_base_form: bool,
    pub grammar: Grammar,
    pub text: String,
    pub translation: String,
    #[serde(default)]
    pub hint: String,
    pub meaning_gloss_ru: String,
    #[serde(default)]
    pub details: Option<Details>,
}

impl GeneratedCard {
    pub fn grammar_value(&self) -> Value {
        serde_json::to_value(&self.grammar).unwrap_or(Value::Null)
    }

    /// `model_dump()` as a JSON object.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}
