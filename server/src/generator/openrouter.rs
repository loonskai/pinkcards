//! OpenRouter chat completions with `response_format: json_schema` and `provider.require_parameters`.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value, json};

use super::prompt::{build_details_prompt, build_user_prompt};
use super::schema::{card_json_schema, details_json_schema};
use super::validate::validate_card;
use super::{GenerationError, GenerationRequest, Generator};
use crate::config::Settings;
use crate::http::{HttpRequest, SharedTransport, post_with_retry};
use crate::models::{Details, GeneratedCard};
use crate::user_settings::UserSettings;

pub struct OpenRouterGenerator {
    s: Arc<Settings>,
    transport: SharedTransport,
    backoff_unit: Duration,
}

impl OpenRouterGenerator {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        Self {
            s,
            transport,
            backoff_unit: Duration::from_secs(1),
        }
    }

    /// Tests: no sleeping between retries (Python passes `sleep=lambda s: None`).
    pub fn without_backoff(mut self) -> Self {
        self.backoff_unit = Duration::ZERO;
        self
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.s.generator.base_url.trim_end_matches('/'))
    }

    fn auth(&self, req: HttpRequest) -> HttpRequest {
        req.header(
            "Authorization",
            format!("Bearer {}", self.s.openrouter_api_key),
        )
        .header("Content-Type", "application/json")
    }

    async fn call(
        &self,
        messages: &[Value],
        schema: &Value,
        model: &str,
    ) -> Result<String, GenerationError> {
        let body = json!({
            "model": model,
            "messages": messages,
            "response_format": {"type": "json_schema", "json_schema": schema},
            "provider": {"require_parameters": true},
        });
        let req = self.auth(HttpRequest::post_json(self.url("/chat/completions"), &body));
        let fail =
            |d: String| GenerationError(format!("OpenRouter request failed: {d} (model {model})"));
        let r = post_with_retry(self.transport.as_ref(), req, self.backoff_unit)
            .await
            .map_err(|e| fail(e.describe()))?;
        let v = r.parse_json().map_err(fail)?;
        v.pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| fail("'choices'".into()))
    }

    fn retry_messages(messages: &[Value], error: &str) -> Vec<Value> {
        let mut m = messages.to_vec();
        if !error.is_empty() {
            m.push(json!({
                "role": "user",
                "content": format!("Your previous answer was invalid: {error}. Fix it and answer again."),
            }));
        }
        m
    }
}

#[async_trait]
impl Generator for OpenRouterGenerator {
    fn model(&self, us: &UserSettings) -> String {
        us.generator_model()
    }

    fn prompt_version(&self, us: &UserSettings) -> String {
        us.prompt_version()
    }

    async fn generate(
        &self,
        req: &GenerationRequest,
        us: &UserSettings,
    ) -> Result<GeneratedCard, GenerationError> {
        let messages = vec![
            json!({"role": "system", "content": us.card_system_prompt()}),
            json!({"role": "user", "content": build_user_prompt(req)}),
        ];
        let schema = card_json_schema();
        let model = us.generator_model();
        let mut error = String::new();
        for _ in 0..2 {
            let msgs = Self::retry_messages(&messages, &error);
            let raw = self.call(&msgs, &schema, &model).await?;
            let card: GeneratedCard = match serde_json::from_str(&raw) {
                Ok(c) => c,
                Err(e) => {
                    error = format!("schema error: {e}");
                    continue;
                }
            };
            let dumped = match card.to_value() {
                Value::Object(m) => m,
                _ => Map::new(),
            };
            let errs = validate_card(&dumped);
            if errs.is_empty() {
                return Ok(card);
            }
            error = errs.join("; ");
        }
        Err(GenerationError(error))
    }

    async fn generate_details(
        &self,
        card: &Map<String, Value>,
        us: &UserSettings,
    ) -> Result<Option<Details>, GenerationError> {
        let messages = vec![
            json!({"role": "system", "content": us.details_system_prompt()}),
            json!({"role": "user", "content": build_details_prompt(card)}),
        ];
        let schema = details_json_schema();
        let model = us.generator_model();
        let mut error = String::new();
        for _ in 0..2 {
            let msgs = Self::retry_messages(&messages, &error);
            let raw = self.call(&msgs, &schema, &model).await?;
            match serde_json::from_str::<Details>(&raw) {
                Ok(d) => return Ok(if d.is_empty() { None } else { Some(d) }),
                Err(e) => error = format!("schema error: {e}"),
            }
        }
        Err(GenerationError(error))
    }

    async fn health(&self) -> (bool, String) {
        if self.s.openrouter_api_key.is_empty() {
            return (false, "OPENROUTER_API_KEY not set".into());
        }
        let req = self.auth(HttpRequest::get(self.url("/auth/key")));
        match self.transport.send(req).await {
            Ok(r) if r.status == 200 => (true, "ok".into()),
            Ok(r) => (false, format!("HTTP {}", r.status)),
            Err(e) => (false, e.0),
        }
    }

    async fn validate_model(&self, model_id: &str) -> Option<Result<(), String>> {
        Some(self.validate_model_inner(model_id).await)
    }
}

impl OpenRouterGenerator {
    async fn validate_model_inner(&self, model_id: &str) -> Result<(), String> {
        if self.s.openrouter_api_key.is_empty() {
            return Err("OPENROUTER_API_KEY not set; cannot validate model".into());
        }
        let url = self.url("/models");
        let unreachable = |e: String| format!("Could not reach OpenRouter models API: {e}");
        let r = self
            .transport
            .send(self.auth(HttpRequest::get(&url)))
            .await
            .map_err(|e| unreachable(e.0))?;
        if let Some(e) = r.status_error(&url) {
            return Err(unreachable(e));
        }
        let v = r.parse_json().map_err(unreachable)?;
        let models = v
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let found = models
            .iter()
            .find(|m| m.get("id").and_then(Value::as_str) == Some(model_id));
        let Some(found) = found else {
            return Err(format!(
                "Model {} was not found on OpenRouter",
                crate::py::repr(model_id)
            ));
        };
        let supports = found
            .get("supported_parameters")
            .and_then(Value::as_array)
            .is_some_and(|p| p.iter().any(|x| x.as_str() == Some("structured_outputs")));
        if !supports {
            return Err(format!(
                "Model {} does not support structured outputs",
                crate::py::repr(model_id)
            ));
        }
        Ok(())
    }
}
