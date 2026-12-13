//! OpenRouter speech client (POST /audio/speech → raw audio bytes, not JSON).
//!
//! Google Gemini TTS models accept only `response_format="pcm"` (24 kHz, 16-bit, mono); PCM is encoded to mp3
//! locally (`tts::mp3::pcm_to_mp3`).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use regex::Regex;
use serde_json::{Map, Value, json};

use super::mp3::{looks_like_mp3, pcm_to_mp3};
use super::{SpeechRequest, Tts, TtsError};
use crate::config::Settings;
use crate::http::{HttpRequest, HttpResponse, SharedTransport, post_with_retry};
use crate::py;
use crate::user_settings::{LANGUAGES, UserSettings};

const HEALTH_TTL: Duration = Duration::from_secs(300);

pub struct OpenRouterTts {
    s: Arc<Settings>,
    transport: SharedTransport,
    backoff_unit: Duration,
    health_cache: Mutex<Option<(Instant, (bool, String))>>,
}

/// Python `repr(bytes)` (for error messages).
fn bytes_repr(b: &[u8]) -> String {
    let quote = if b.contains(&b'\'') && !b.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut out = format!("b{quote}");
    for &c in b {
        match c {
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            c if c as char == quote => {
                out.push('\\');
                out.push(c as char);
            }
            0x20..=0x7e => out.push(c as char),
            c => out.push_str(&format!("\\x{c:02x}")),
        }
    }
    out.push(quote);
    out
}

fn capture_u32(re: &str, s: &str) -> Option<u32> {
    Regex::new(re)
        .ok()?
        .captures(s)?
        .get(1)?
        .as_str()
        .parse()
        .ok()
}

impl OpenRouterTts {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        Self {
            s,
            transport,
            backoff_unit: Duration::from_secs(1),
            health_cache: Mutex::new(None),
        }
    }

    /// Tests: no sleeping between retries.
    pub fn without_backoff(mut self) -> Self {
        self.backoff_unit = Duration::ZERO;
        self
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.s.tts.base_url.trim_end_matches('/'))
    }

    fn auth(&self, req: HttpRequest) -> HttpRequest {
        req.header(
            "Authorization",
            format!("Bearer {}", self.s.openrouter_api_key),
        )
        .header("Content-Type", "application/json")
    }

    /// Gemini only does pcm; everything else gets the configured format (mp3).
    fn format_for(&self, model: &str) -> String {
        if model.starts_with("google/") {
            "pcm".into()
        } else {
            self.s.tts.format.clone()
        }
    }

    async fn post(&self, body: &Value) -> Result<HttpResponse, TtsError> {
        let req = self.auth(HttpRequest::post_json(self.url("/audio/speech"), body));
        post_with_retry(self.transport.as_ref(), req, self.backoff_unit)
            .await
            .map_err(|e| {
                let model = body.get("model").and_then(Value::as_str).unwrap_or("");
                TtsError(format!(
                    "OpenRouter TTS failed: {} (model {model})",
                    e.describe()
                ))
            })
    }

    pub async fn synthesize_raw(
        &self,
        text: &str,
        voice: &str,
        fmt: &str,
        model: &str,
        instruction: &str,
    ) -> Result<HttpResponse, TtsError> {
        let mut body = Map::new();
        body.insert("model".into(), json!(model));
        body.insert("input".into(), json!(text));
        body.insert("voice".into(), json!(voice));
        body.insert("response_format".into(), json!(fmt));
        let instr = py::strip(instruction);
        if !instr.is_empty() {
            body.insert("instructions".into(), json!(instr));
        }
        self.post(&Value::Object(body)).await
    }

    /// `GET /models?output_modalities=speech` → `data`.
    pub async fn speech_models(&self) -> Result<Vec<Value>, String> {
        let url = self.url("/models?output_modalities=speech");
        let r = self
            .transport
            .send(self.auth(HttpRequest::get(&url)))
            .await
            .map_err(|e| e.0)?;
        if let Some(e) = r.status_error(&url) {
            return Err(e);
        }
        let v = r.parse_json()?;
        v.get("data")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| "'data'".to_string())
    }

    fn by_id(models: &[Value], id: &str) -> Option<Value> {
        models
            .iter()
            .find(|m| m.get("id").and_then(Value::as_str) == Some(id))
            .cloned()
    }

    fn voices_of(m: &Value) -> Vec<String> {
        m.get("supported_voices")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub async fn validate_speech_model(&self, model_id: &str) -> Result<Vec<String>, String> {
        if model_id.is_empty() {
            return Ok(vec![]);
        }
        if self.s.openrouter_api_key.is_empty() {
            return Err("OPENROUTER_API_KEY not set; cannot validate TTS model".into());
        }
        let models = self
            .speech_models()
            .await
            .map_err(|e| format!("Could not reach OpenRouter speech models API: {e}"))?;
        let m = Self::by_id(&models, model_id).ok_or_else(|| {
            format!(
                "Model {} is not an OpenRouter speech model",
                py::repr(model_id)
            )
        })?;
        Ok(Self::voices_of(&m))
    }

    async fn health_uncached(&self, us: &UserSettings) -> Result<(bool, String), String> {
        let models = self.speech_models().await?;
        let model = us.tts_model();
        let Some(m) = Self::by_id(&models, &model) else {
            return Ok((
                false,
                format!(
                    "TTS model {} is not an OpenRouter speech model",
                    py::repr(&model)
                ),
            ));
        };
        let voices = Self::voices_of(&m);
        let bad: Vec<String> = self
            .enabled_languages(us)
            .into_iter()
            .filter(|l| !voices.is_empty() && !voices.contains(&us.tts_voice(Some(l))))
            .collect();
        Ok(if bad.is_empty() {
            (true, "ok".into())
        } else {
            (
                false,
                format!("TTS voice for {} not in {model} voices", bad.join(",")),
            )
        })
    }

    fn enabled_languages(&self, us: &UserSettings) -> Vec<String> {
        let mut langs: std::collections::BTreeSet<String> =
            self.s.tts.languages.keys().cloned().collect();
        langs.extend(LANGUAGES.iter().map(|s| s.to_string()));
        langs
            .into_iter()
            .filter(|l| us.tts_enabled(Some(l)))
            .collect()
    }
}

#[async_trait]
impl Tts for OpenRouterTts {
    async fn synthesize(
        &self,
        req: &SpeechRequest,
        us: &UserSettings,
    ) -> Result<Vec<u8>, TtsError> {
        // `language` is not sent: speech models detect it from the text.
        let model = req.model.clone().unwrap_or_else(|| us.tts_model());
        let voice = req
            .voice
            .clone()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| us.tts_voice(Some(&req.language)));
        let instruction = req
            .instruction
            .clone()
            .unwrap_or_else(|| us.tts_voice_instruction(Some(&req.language)));
        if model.is_empty() || voice.is_empty() {
            return Err(TtsError(format!(
                "TTS model/voice not configured for {}",
                py::repr(&req.language)
            )));
        }
        if py::strip(&req.text).is_empty() {
            return Err(TtsError("nothing to read".into()));
        }
        let fmt = self.format_for(&model);
        let r = match self
            .synthesize_raw(&req.text, &voice, &fmt, &model, &instruction)
            .await
        {
            Ok(r) => r,
            // Unknown model that only does pcm: retry once with pcm.
            Err(e) if fmt != "pcm" && e.0.contains("HTTP 400") && e.0.contains("pcm") => {
                self.synthesize_raw(&req.text, &voice, "pcm", &model, &instruction)
                    .await?
            }
            Err(e) => return Err(e),
        };
        let ctype = r.header("content-type").unwrap_or("").to_string();
        let data = r.body;
        if ctype.contains("json") || data.is_empty() {
            return Err(TtsError(format!(
                "OpenRouter TTS returned no audio: {} (model {model})",
                bytes_repr(&data[..data.len().min(200)])
            )));
        }
        if ctype.contains("pcm") || (fmt == "pcm" && !looks_like_mp3(&data)) {
            let rate = capture_u32(r"rate=(\d+)", &ctype).unwrap_or(24_000);
            let channels = capture_u32(r"channels=(\d+)", &ctype).unwrap_or(1);
            let channels = u8::try_from(channels).unwrap_or(1);
            return tokio::task::spawn_blocking(move || pcm_to_mp3(&data, rate, channels, 64))
                .await
                .map_err(|e| TtsError(e.to_string()))?
                .map_err(TtsError);
        }
        if looks_like_mp3(&data) {
            return Ok(data);
        }
        Err(TtsError(format!(
            "unexpected audio content-type {} (model {model})",
            py::repr(&ctype)
        )))
    }

    /// Config sanity (model exists, voices are valid) for the enabled languages. Cached for 5 min.
    async fn health(&self, us: &UserSettings) -> (bool, String) {
        if self.enabled_languages(us).is_empty() {
            return (true, "tts off".into());
        }
        if let Ok(guard) = self.health_cache.lock()
            && let Some((at, res)) = guard.as_ref()
            && at.elapsed() < HEALTH_TTL
        {
            return res.clone();
        }
        match self.health_uncached(us).await {
            Ok(res) => {
                if let Ok(mut guard) = self.health_cache.lock() {
                    *guard = Some((Instant::now(), res.clone()));
                }
                res
            }
            Err(e) => (false, format!("TTS check failed: {e}")),
        }
    }

    async fn validate_model(&self, model_id: &str) -> Option<Result<Vec<String>, String>> {
        Some(self.validate_speech_model(model_id).await)
    }

    async fn voices_for_model(
        &self,
        model_id: Option<&str>,
        us: &UserSettings,
    ) -> Option<Result<Value, String>> {
        let model = model_id
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| us.tts_model());
        if model.is_empty() {
            return Some(Ok(json!({"model": "", "voices": []})));
        }
        Some(
            self.validate_speech_model(&model)
                .await
                .map(|voices| json!({"model": model, "voices": voices})),
        )
    }

    fn invalidate_cache(&self) {
        if let Ok(mut guard) = self.health_cache.lock() {
            *guard = None;
        }
    }
}
