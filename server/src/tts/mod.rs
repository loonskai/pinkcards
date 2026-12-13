//! Text-to-speech: spoken text / hashes / file names, the `Tts` trait, the OpenRouter client, mp3 encoding.

pub mod base;
pub mod mp3;
pub mod openrouter;

use async_trait::async_trait;
use serde_json::Value;

use crate::user_settings::UserSettings;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct TtsError(pub String);

/// What the service asks a TTS client to read (Python `Service._tts_synthesize` arguments).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpeechRequest {
    pub text: String,
    pub language: String,
    /// `None` = the voice configured for `language`.
    pub voice: Option<String>,
    /// `None` = the voice instruction configured for `language`; `Some("")` = none.
    pub instruction: Option<String>,
    /// `None` = the configured TTS model.
    pub model: Option<String>,
}

impl SpeechRequest {
    pub fn new(text: &str, language: &str) -> Self {
        Self {
            text: text.into(),
            language: language.into(),
            ..Default::default()
        }
    }
}

/// Mirrors the Python `TTS` ABC. `us` supplies configured defaults (a job's snapshot, or live settings).
#[async_trait]
pub trait Tts: Send + Sync {
    /// mp3 bytes for the text, or `TtsError`.
    async fn synthesize(&self, req: &SpeechRequest, us: &UserSettings)
    -> Result<Vec<u8>, TtsError>;

    async fn health(&self, us: &UserSettings) -> (bool, String);

    /// Verify a speech model; returns its voices. `None` = this client cannot validate models.
    async fn validate_model(&self, _model_id: &str) -> Option<Result<Vec<String>, String>> {
        None
    }

    /// `{"model", "voices"}` for the voices endpoint. `None` = not supported by this client.
    async fn voices_for_model(
        &self,
        _model_id: Option<&str>,
        _us: &UserSettings,
    ) -> Option<Result<Value, String>> {
        None
    }

    /// Drop any cached health result (after TTS settings change).
    fn invalidate_cache(&self) {}
}
