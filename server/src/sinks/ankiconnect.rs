//! AnkiConnect client (API version 6).

use std::sync::{Arc, LazyLock};

use base64::Engine;
use regex::Regex;
use serde_json::{Map, Value, json};

use super::{PushResult, base_name, card_id, field, tags};
use crate::config::Settings;
use crate::generator::validate::validate_cloze_text;
use crate::http::{HttpRequest, SharedTransport};
use crate::py;
use crate::tts::base::{PY_WS, re};
use crate::user_settings::UserSettings;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct AnkiConnectError(pub String);

static BREAK_RE: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"(?i)<[{PY_WS}]*(br|/p|/div|/li)[{PY_WS}]*/?>")));
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]*>"));

/// Progress hook: `(done, total, card)`.
pub type PushProgress<'a> = &'a (dyn Fn(usize, usize, &Map<String, Value>) + Send + Sync);

pub struct AnkiConnect {
    s: Arc<Settings>,
    url: String,
    transport: SharedTransport,
}

/// Python list repr of strings: `['a', 'b']`.
fn py_list(v: &[String]) -> String {
    let parts: Vec<String> = v.iter().map(|s| py::repr(s)).collect();
    format!("[{}]", parts.join(", "))
}

impl AnkiConnect {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        let url = s.anki.connect_url.clone();
        Self { s, url, transport }
    }

    pub async fn invoke(&self, action: &str, params: Value) -> Result<Value, AnkiConnectError> {
        let params = if params.is_null() { json!({}) } else { params };
        let body = json!({"action": action, "version": 6, "params": params});
        let r = self
            .transport
            .send(HttpRequest::post_json(&self.url, &body))
            .await
            .map_err(|e| AnkiConnectError(format!("AnkiConnect unreachable: {}", e.0)))?;
        if let Some(e) = r.status_error(&self.url) {
            return Err(AnkiConnectError(format!("AnkiConnect unreachable: {e}")));
        }
        let data = r.parse_json().map_err(AnkiConnectError)?;
        if let Some(err) = data.get("error").filter(|e| py::truthy(e)) {
            return Err(AnkiConnectError(match err {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            }));
        }
        Ok(data.get("result").cloned().unwrap_or(Value::Null))
    }

    fn strings(v: &Value) -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub async fn deck_names(&self) -> Result<Vec<String>, AnkiConnectError> {
        let mut names = Self::strings(&self.invoke("deckNames", Value::Null).await?);
        names.sort();
        Ok(names)
    }

    /// Startup checks; returns a list of problems (empty = OK). Push is refused if non-empty.
    pub async fn check(&self, us: &UserSettings) -> Vec<String> {
        match self.check_inner(us).await {
            Ok(p) => p,
            Err(e) => vec![e.0],
        }
    }

    async fn check_inner(&self, us: &UserSettings) -> Result<Vec<String>, AnkiConnectError> {
        let a = &self.s.anki;
        if let Err(e) = self.invoke("version", Value::Null).await {
            return Ok(vec![e.0]);
        }
        let mut problems = Vec::new();
        let models = Self::strings(&self.invoke("modelNames", Value::Null).await?);
        let nt = py::repr(&a.note_type);
        if !models.contains(&a.note_type) {
            problems.push(format!("note type {nt} not found"));
        } else {
            let mut fields = Self::strings(
                &self
                    .invoke("modelFieldNames", json!({"modelName": a.note_type}))
                    .await?,
            );
            let audio = "Audio".to_string();
            if a.expected_fields.contains(&audio) && !fields.contains(&audio) {
                problems.push(format!(
                    "add a field named Audio to note type {nt} and put {{{{Audio}}}} on the back template -- see README"
                ));
                fields.push(audio); // compare the rest below without reporting Audio twice
            }
            if fields != a.expected_fields {
                let hint = if a.note_type == "Cloze" {
                    " — this may be a clash with Anki's built-in 'Cloze'; rename your note type \
                     (e.g. 'Cloze RU') in Anki and update anki.note_type in config.toml"
                } else {
                    ""
                };
                problems.push(format!(
                    "note type {nt} fields {} != expected {}{hint}",
                    py_list(&fields),
                    py_list(&a.expected_fields)
                ));
            }
        }
        let decks = Self::strings(&self.invoke("deckNames", Value::Null).await?);
        for (lang, deck) in us.decks() {
            if !decks.contains(&deck) {
                problems.push(format!("deck {} ({lang}) does not exist", py::repr(&deck)));
            }
        }
        Ok(problems)
    }

    pub async fn health(&self, us: &UserSettings) -> (bool, String) {
        let problems = self.check(us).await;
        if problems.is_empty() {
            (true, "ok".into())
        } else {
            (false, problems.join("; "))
        }
    }

    /// `{"templates": {name: {Front, Back}}, "css": ...}` of the configured note type.
    pub async fn model_templates(&self) -> Result<(Map<String, Value>, String), AnkiConnectError> {
        let n = json!({"modelName": self.s.anki.note_type});
        let templates = self.invoke("modelTemplates", n.clone()).await?;
        let styling = self.invoke("modelStyling", n).await?;
        let css = styling
            .get("css")
            .and_then(Value::as_str)
            .ok_or_else(|| AnkiConnectError("'css'".into()))?
            .to_string();
        Ok((templates.as_object().cloned().unwrap_or_default(), css))
    }

    /// Field search with escaping of `\ " * _ :` per Anki search syntax.
    pub fn find_query(deck: &str, expression: &str) -> String {
        let mut esc = expression.to_string();
        for ch in ['\\', '"', '*', '_'] {
            esc = esc.replace(ch, &format!("\\{ch}"));
        }
        esc = esc.replace(':', "\\:");
        format!("deck:\"{deck}\" \"Expression:{esc}\"")
    }

    pub async fn known_in_anki(&self, deck: &str, expression: &str) -> bool {
        self.invoke(
            "findNotes",
            json!({"query": Self::find_query(deck, expression)}),
        )
        .await
        .map(|v| py::truthy(&v))
        .unwrap_or(false)
    }

    /// Text with markup removed and whitespace collapsed (for comparing note Text fields).
    pub fn plain(html_text: &str) -> String {
        let t = BREAK_RE.replace_all(html_text, " ");
        let t = TAG_RE.replace_all(&t, "");
        py::strip(&py::collapse_ws(&py::html_unescape(&t))).to_string()
    }

    /// Notes in `deck` whose Expression was searched and whose Text field equals `text` (markup/whitespace
    /// insensitive). The search is only a pre-filter; the Text comparison is what decides.
    pub async fn find_note_ids(
        &self,
        deck: &str,
        expression: &str,
        text: &str,
    ) -> Result<Vec<i64>, AnkiConnectError> {
        let ids = self
            .invoke(
                "findNotes",
                json!({"query": Self::find_query(deck, expression)}),
            )
            .await?;
        if !py::truthy(&ids) {
            return Ok(vec![]);
        }
        let want = Self::plain(text);
        let infos = self.invoke("notesInfo", json!({"notes": ids})).await?;
        let mut out = Vec::new();
        for n in infos.as_array().map(Vec::as_slice).unwrap_or_default() {
            let value = n
                .pointer("/fields/Text/value")
                .and_then(Value::as_str)
                .unwrap_or("");
            if Self::plain(value) == want {
                out.push(
                    n.get("noteId")
                        .and_then(Value::as_i64)
                        .ok_or_else(|| AnkiConnectError("'noteId'".into()))?,
                );
            }
        }
        Ok(out)
    }

    pub fn fields(c: &Map<String, Value>) -> Value {
        let raw = |k: &str| c.get(k).cloned().unwrap_or(Value::Null);
        let audio = field(c, "audio_file");
        json!({
            "Text": raw("text"), "Expression": raw("expression"),
            "Translation": raw("translation"),
            "HINT": field(c, "hint"), "NOTE": field(c, "note"),
            "Audio": if audio.is_empty() { String::new() } else { format!("[sound:{audio}]") },
        })
    }

    pub async fn store_media_file(&self, filename: &str) -> Result<(), AnkiConnectError> {
        let path = self.s.audio_dir().join(base_name(filename));
        let data = tokio::fs::read(&path)
            .await
            .map_err(|e| AnkiConnectError(os_error(&e, &path)))?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(data);
        self.invoke("storeMediaFile", json!({"filename": filename, "data": b64}))
            .await?;
        Ok(())
    }

    pub async fn push(
        &self,
        cards: &[Map<String, Value>],
        us: &UserSettings,
        on_progress: Option<PushProgress<'_>>,
    ) -> Result<Vec<PushResult>, AnkiConnectError> {
        let problems = self.check(us).await;
        if !problems.is_empty() {
            return Err(AnkiConnectError(problems.join("; ")));
        }
        let total = cards.len();
        let mut out = Vec::new();
        for (idx, c) in cards.iter().enumerate() {
            // one addNote per card: addNotes hides per-item errors
            if let Some(p) = on_progress {
                p(idx, total, c);
            }
            let errs = validate_cloze_text(field(c, "text"));
            if !errs.is_empty() {
                out.push(PushResult::failed(
                    card_id(c),
                    format!("invalid cloze: {}", errs.join("; ")),
                ));
                continue;
            }
            match self.add_one(c).await {
                Ok(nid) => out.push(PushResult::ok(card_id(c), nid)),
                Err(e) => out.push(PushResult::failed(card_id(c), e.0)),
            }
            if let Some(p) = on_progress {
                p(idx + 1, total, c);
            }
        }
        Ok(out)
    }

    async fn add_one(&self, c: &Map<String, Value>) -> Result<Option<i64>, AnkiConnectError> {
        let audio = field(c, "audio_file");
        if !audio.is_empty() {
            // explicit storeMediaFile gives clearer errors than addNote's `audio`
            self.store_media_file(audio).await?;
        }
        let nid = self
            .invoke(
                "addNote",
                json!({"note": {
                    "deckName": c.get("deck").cloned().unwrap_or(Value::Null), "modelName": self.s.anki.note_type,
                    "fields": Self::fields(c), "tags": tags(c),
                    "options": {"allowDuplicate": false, "duplicateScope": "deck"},
                }}),
            )
            .await?;
        Ok(nid.as_i64())
    }
}

/// Python `str(OSError)`: `[Errno 2] No such file or directory: '/path'`.
pub fn os_error(e: &std::io::Error, path: &std::path::Path) -> String {
    let p = py::repr(&path.to_string_lossy());
    match e.raw_os_error() {
        Some(code) => {
            let msg = e.to_string();
            let msg = msg.split(" (os error").next().unwrap_or(&msg).to_string();
            format!("[Errno {code}] {msg}: {p}")
        }
        None => format!("{e}: {p}"),
    }
}
