//! Card generation: request shape, the `Generator` trait, prompts, schemas, validation, NOTE HTML.

pub mod note;
pub mod openrouter;
pub mod prompt;
pub mod schema;
pub mod validate;

use async_trait::async_trait;
use serde_json::{Map, Value};

use crate::models::{Details, GeneratedCard};
use crate::user_settings::UserSettings;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GenerationRequest {
    pub text: String,
    pub source: String,
    pub book_title: Option<String>,
    pub author: Option<String>,
    pub zotero_language: Option<String>,
    /// Fixed for Sheets.
    pub language_hint: Option<String>,
    pub instruction: Option<String>,
    pub excluded_meanings: Vec<String>,
    pub excluded_forms: Vec<String>,
    pub regen_instruction: Option<String>,
    /// "Change language".
    pub force_language: Option<String>,
    /// For new_form / another_meaning children.
    pub lemma: Option<String>,
    /// Languages with `details` enabled (`None` = feature off).
    pub details_languages: Option<Vec<String>>,
}

impl GenerationRequest {
    pub fn new(text: &str, source: &str) -> Self {
        Self {
            text: text.into(),
            source: source.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct GenerationError(pub String);

/// Mirrors the Python `Generator` ABC.
///
/// The OpenRouter client reads model and prompts from the `UserSettings` it is given (a job's snapshot);
/// test fakes ignore it and report their own `model` / `prompt_version`.
#[async_trait]
pub trait Generator: Send + Sync {
    fn model(&self, us: &UserSettings) -> String;
    fn prompt_version(&self, us: &UserSettings) -> String;

    /// A schema-valid card, or `GenerationError`.
    async fn generate(
        &self,
        req: &GenerationRequest,
        us: &UserSettings,
    ) -> Result<GeneratedCard, GenerationError>;

    /// Notes for an existing card (never changes the sentence).
    async fn generate_details(
        &self,
        _card: &Map<String, Value>,
        _us: &UserSettings,
    ) -> Result<Option<Details>, GenerationError> {
        Err(GenerationError(
            "generate_details is not implemented".into(),
        ))
    }

    async fn health(&self) -> (bool, String);

    /// Check that a model exists and supports structured outputs. `None` = this generator cannot
    /// validate models (Python: no `validate_model` attribute).
    async fn validate_model(&self, _model_id: &str) -> Option<Result<(), String>> {
        None
    }
}
