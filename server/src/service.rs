//! Orchestration: Sync, card actions, settings, Push and Export (`service.py`). Used by the API and tests.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use serde_json::{Map, Value, json};

use crate::config::Settings;
use crate::dedup::slugify;
use crate::error::{Error, Result};
use crate::generator::note::build_note;
use crate::generator::validate::validate_card;
use crate::generator::{GenerationError, GenerationRequest, Generator};
use crate::models::{GeneratedCard, card_kind, card_status, note_status, source_kind};
use crate::py;
use crate::sinks::ankiconnect::{AnkiConnect, AnkiConnectError, os_error};
use crate::sinks::apkg::ApkgSink;
use crate::sources::SourceAdapter;
use crate::store::backup::make_backup;
use crate::store::{Event, Row_, Store, now};
use crate::tts::base::{audio_filename, sample, sha1_of, text_hash, tts_text};
use crate::tts::{SpeechRequest, Tts, TtsError};
use crate::user_settings::{LANGUAGES, UserSettings, user_settings, validate_setting};

/// Cards that are (or should now be) notes in Anki.
pub const DELIVERED: [&str; 2] = [card_status::SENT, card_status::EXPORTED];

pub type ProgressFn = Arc<dyn Fn(&str, i64, i64, Option<&str>) + Send + Sync>;
pub type CancelFn = Arc<dyn Fn() -> bool + Send + Sync>;

/// Progress and cancel hooks of a job (no-ops by default).
#[derive(Clone, Default)]
pub struct Hooks {
    pub progress: Option<ProgressFn>,
    pub cancelled: Option<CancelFn>,
}

impl Hooks {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn prog(&self, phase: &str, done: usize, total: usize, item: Option<&str>) {
        if let Some(p) = &self.progress {
            p(phase, done as i64, total as i64, item);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.as_ref().is_some_and(|c| c())
    }
}

/// Result of a single-card action that may also touch Anki.
#[derive(Debug, Clone)]
pub struct CardResult {
    pub card: Row_,
    /// `null` or the Anki update report.
    pub anki: Value,
    /// regenerate_details only: the generation error.
    pub error: Option<String>,
}

/// Which details `_note_for` renders.
enum NoteDetails {
    /// The card's stored details (kept through edits).
    Stored,
    Given(Option<Value>),
}

pub struct Service {
    pub s: Arc<Settings>,
    pub store: Arc<Store>,
    /// In Sync order.
    pub sources: Vec<(String, Box<dyn SourceAdapter>)>,
    pub generator: Arc<dyn Generator>,
    pub anki: Option<AnkiConnect>,
    pub tts: Option<Arc<dyn Tts>>,
}

// ---- small row helpers ----

pub(crate) fn get_str<'a>(c: &'a Row_, k: &str) -> Option<&'a str> {
    c.get(k).and_then(Value::as_str)
}

fn truthy(c: &Row_, k: &str) -> bool {
    c.get(k).is_some_and(py::truthy)
}

fn status_of(c: &Row_) -> &str {
    get_str(c, "status").unwrap_or("")
}

fn id_of(c: &Row_) -> i64 {
    c.get("id").and_then(Value::as_i64).unwrap_or(0)
}

/// `c.get("expression") or f"#{id}"`.
fn label(c: &Row_, id: i64) -> String {
    match get_str(c, "expression") {
        Some(e) if !e.is_empty() => e.to_string(),
        _ => format!("#{id}"),
    }
}

/// Non-empty string field.
fn non_empty<'a>(c: &'a Row_, k: &str) -> Option<&'a str> {
    get_str(c, k).filter(|s| !s.is_empty())
}

fn opt(s: Option<&str>) -> Value {
    s.map_or(Value::Null, Value::from)
}

fn ev<'a>(
    id: i64,
    event: &'a str,
    old: Option<String>,
    new: Option<String>,
    detail: Option<String>,
) -> Event<'a> {
    Event {
        entity: "card",
        entity_id: id.to_string(),
        event,
        old,
        new,
        detail,
    }
}

/// Status allowed for regenerate-audio (`also` adds `generated` for regenerate-details).
pub fn regen_ok_status(c: &Row_, with_generated: bool) -> bool {
    let st = status_of(c);
    let delivered = [
        card_status::APPROVED,
        card_status::SENT,
        card_status::EXPORTED,
    ]
    .contains(&st)
        || (with_generated && st == card_status::GENERATED);
    delivered || (st == card_status::FAILED && truthy(c, "text") && validate_card(c).is_empty())
}

fn tts_message(e: &TtsError) -> String {
    if e.0.is_empty() {
        "TTSError".into()
    } else {
        e.0.clone()
    }
}

impl Service {
    pub fn new(
        s: Arc<Settings>,
        store: Arc<Store>,
        sources: Vec<(String, Box<dyn SourceAdapter>)>,
        generator: Arc<dyn Generator>,
        anki: Option<AnkiConnect>,
        tts: Option<Arc<dyn Tts>>,
    ) -> Self {
        Self {
            s,
            store,
            sources,
            generator,
            anki,
            tts,
        }
    }

    /// Current effective user settings (Python `self.us`, read at call time).
    pub async fn us(&self) -> Result<UserSettings> {
        Ok(user_settings(&self.store, &self.s).await?)
    }

    async fn resolve(&self, us: Option<UserSettings>) -> Result<UserSettings> {
        match us {
            Some(u) => Ok(u),
            None => self.us().await,
        }
    }

    async fn card(&self, id: i64) -> Result<Row_> {
        self.store
            .get_card(id)
            .await?
            .ok_or_else(|| Error::Internal(format!("card #{id} not found")))
    }

    async fn log(&self, e: Event<'_>) -> Result<()> {
        Ok(self.store.log(e).await?)
    }

    // ---- settings ----

    /// Validate and persist user settings. Validates models against OpenRouter when changed.
    pub async fn update_settings(&self, patch: &Value) -> Result<Value> {
        let Some(obj) = patch.as_object().filter(|o| !o.is_empty()) else {
            return Err(Error::Invalid(
                "settings payload must be a non-empty object".into(),
            ));
        };
        let mut validated: Vec<(String, Value)> = Vec::new();
        for (k, v) in obj {
            validated.push((k.clone(), validate_setting(k, v)?));
        }
        let us = self.us().await?;
        let get = |k: &str| {
            validated
                .iter()
                .find(|(kk, _)| kk == k)
                .map(|(_, v)| v.clone())
        };
        if let Some(m) = get("generator.model")
            && m.as_str() != Some(us.generator_model().as_str())
            && let Some(Err(e)) = self
                .generator
                .validate_model(m.as_str().unwrap_or(""))
                .await
        {
            return Err(Error::Invalid(e));
        }
        if let Some(m) = get("tts.model")
            && m.as_str() != Some(us.tts_model().as_str())
            && py::truthy(&m)
            && let Some(tts) = &self.tts
            && let Some(Err(e)) = tts.validate_model(m.as_str().unwrap_or("")).await
        {
            return Err(Error::Invalid(e));
        }
        for (k, v) in &validated {
            self.store.set_setting(k, v).await?;
            if let Some(lang) = deck_key_lang(k) {
                self.store.update_unsent_deck(lang, v.as_str()).await?;
            }
        }
        if let Some(tts) = &self.tts
            && validated.iter().any(|(k, _)| invalidates_tts(k))
        {
            tts.invalidate_cache();
        }
        Ok(self.us().await?.dump())
    }

    /// Delete a DB override so `key` falls back to its config.toml / built-in default.
    pub async fn reset_setting(&self, key: &str) -> Result<Value> {
        let us = self.us().await?;
        validate_setting(key, &us.default_value(key)?)?;
        self.store.delete_setting(key).await?;
        if let Some(lang) = deck_key_lang(key) {
            let deck = self.us().await?.deck(Some(lang));
            self.store.update_unsent_deck(lang, deck.as_deref()).await?;
        }
        if let Some(tts) = &self.tts
            && invalidates_tts(key)
        {
            tts.invalidate_cache();
        }
        Ok(self.us().await?.dump())
    }

    // ---- generator / tts wrappers ----

    async fn tts_synthesize(
        &self,
        text: &str,
        language: &str,
        voice: &str,
        instruction: &str,
        model: &str,
        us: &UserSettings,
    ) -> std::result::Result<Vec<u8>, TtsError> {
        let Some(tts) = &self.tts else {
            return Err(TtsError("TTS client not configured".into()));
        };
        let req = SpeechRequest {
            text: text.into(),
            language: language.into(),
            voice: Some(voice.into()),
            instruction: Some(instruction.into()),
            model: Some(model.into()),
        };
        tts.synthesize(&req, us).await
    }

    // ---- audio ----

    pub fn audio_path(&self, name: &str) -> PathBuf {
        self.s.audio_dir().join(base_name(name))
    }

    /// Stored file exists and was made from the card's current text + voice instruction.
    pub fn audio_valid(&self, c: &Row_, u: &UserSettings) -> bool {
        let Some(f) = non_empty(c, "audio_file") else {
            return false;
        };
        let Some(text) = non_empty(c, "text") else {
            return false;
        };
        let instr = u.tts_voice_instruction(get_str(c, "language"));
        get_str(c, "audio_text_hash") == Some(text_hash(Some(text), &instr).as_str())
            && self.audio_path(f).is_file()
    }

    async fn drop_audio_file(&self, name: Option<&str>, keep: Option<&str>) {
        if let Some(n) = name.filter(|n| !n.is_empty())
            && Some(n) != keep
        {
            // missing_ok=True
            let _ = tokio::fs::remove_file(self.audio_path(n)).await;
        }
    }

    async fn write_audio(&self, name: &str, mp3: &[u8]) -> std::io::Result<()> {
        tokio::fs::create_dir_all(self.s.audio_dir()).await?;
        let tmp = self.audio_path(&format!("{name}.tmp"));
        tokio::fs::write(&tmp, mp3).await?;
        tokio::fs::rename(&tmp, self.audio_path(name)).await
    }

    fn audio_cols_clear() -> Vec<(&'static str, Value)> {
        [
            "audio_file",
            "audio_text_hash",
            "audio_model",
            "audio_voice",
            "audio_at",
        ]
        .into_iter()
        .map(|k| (k, Value::Null))
        .collect()
    }

    /// Make sure the card has up-to-date audio. Never fails on TTS problems; they go to `audio_error`.
    /// Returns the refreshed card. `force` ignores the hash cache.
    pub async fn ensure_audio(
        &self,
        card_id: i64,
        force: bool,
        us: Option<UserSettings>,
    ) -> Result<Row_> {
        let u = self.resolve(us).await?;
        let cid = card_id;
        let c = self.card(cid).await?;
        let lang = get_str(&c, "language");
        if !u.tts_enabled(lang) {
            let mut fields: Vec<(&str, Value)> = Vec::new();
            let mut clear = false;
            if truthy(&c, "audio_file") && !DELIVERED.contains(&status_of(&c)) {
                self.drop_audio_file(get_str(&c, "audio_file"), None).await;
                fields = Self::audio_cols_clear();
                clear = true;
            }
            if truthy(&c, "audio_error") || clear {
                fields.insert(0, ("audio_error", Value::Null));
                self.store.update_card(cid, fields).await?;
            }
            return self.card(cid).await;
        }
        let Some(text) = non_empty(&c, "text") else {
            return Ok(c);
        };
        let instr = u.tts_voice_instruction(lang);
        let h = text_hash(Some(text), &instr);
        if !force && self.audio_valid(&c, &u) {
            if truthy(&c, "audio_error") {
                self.store
                    .update_card(cid, vec![("audio_error", Value::Null)])
                    .await?;
            }
            return self.card(cid).await;
        }
        let language = lang.unwrap_or("");
        let voice = u.tts_voice(lang);
        let tts_model = u.tts_model();
        let name = audio_filename(cid, &h);
        let made = match self
            .tts_synthesize(
                &tts_text(Some(text)),
                language,
                &voice,
                &instr,
                &tts_model,
                &u,
            )
            .await
        {
            Ok(mp3) => self
                .write_audio(&name, &mp3)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(tts_message(&e)),
        };
        if let Err(msg) = made {
            self.log(ev(cid, "audio_failed", None, None, Some(msg.clone())))
                .await?;
            self.store
                .update_card(cid, vec![("audio_error", Value::from(msg))])
                .await?;
            return self.card(cid).await;
        }
        self.drop_audio_file(get_str(&c, "audio_file"), Some(&name))
            .await;
        self.log(ev(
            cid,
            "audio_generated",
            get_str(&c, "audio_file").map(str::to_string),
            Some(name.clone()),
            Some(format!("{tts_model} / {voice}")),
        ))
        .await?;
        self.store
            .update_card(cid, audio_done_fields(&name, &h, &tts_model, &voice))
            .await?;
        self.card(cid).await
    }

    /// Fresh audio for approved / failed (with content) / sent cards. Sent cards are updated in Anki too.
    /// Cancel discards the synthesized audio without touching disk, DB, or Anki.
    pub async fn regenerate_audio(
        &self,
        card_id: i64,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<CardResult>> {
        let u = self.resolve(us).await?;
        let c = self.card(card_id).await?;
        if !regen_ok_status(&c, false) {
            return Err(Error::Invalid(
                "audio can only be regenerated for approved, failed, exported or sent cards".into(),
            ));
        }
        let lang = get_str(&c, "language");
        if !u.tts_enabled(lang) {
            return Err(Error::Invalid(format!(
                "audio is not enabled for language {}",
                py::repr_opt(lang)
            )));
        }
        let lbl = label(&c, card_id);
        hooks.prog("Generating audio", 0, 1, Some(&lbl));
        let instr = u.tts_voice_instruction(lang);
        let text = get_str(&c, "text");
        let h = text_hash(text, &instr);
        let voice = u.tts_voice(lang);
        let tts_model = u.tts_model();
        let name = audio_filename(card_id, &h);
        let old = get_str(&c, "audio_file").map(str::to_string);

        let mp3 = match self
            .tts_synthesize(
                &tts_text(text),
                lang.unwrap_or(""),
                &voice,
                &instr,
                &tts_model,
                &u,
            )
            .await
        {
            Ok(m) => m,
            Err(e) => {
                if hooks.is_cancelled() {
                    return Ok(None);
                }
                let msg = tts_message(&e);
                self.log(ev(card_id, "audio_failed", None, None, Some(msg.clone())))
                    .await?;
                self.store
                    .update_card(card_id, vec![("audio_error", Value::from(msg))])
                    .await?;
                return Ok(Some(CardResult {
                    card: self.card(card_id).await?,
                    anki: Value::Null,
                    error: None,
                }));
            }
        };
        if hooks.is_cancelled() {
            return Ok(None);
        }
        self.write_audio(&name, &mp3).await?;
        self.drop_audio_file(old.as_deref(), Some(&name)).await;
        self.log(ev(
            card_id,
            "audio_generated",
            old.clone(),
            Some(name.clone()),
            Some(format!("{tts_model} / {voice}")),
        ))
        .await?;
        self.store
            .update_card(card_id, audio_done_fields(&name, &h, &tts_model, &voice))
            .await?;
        let mut new = self.card(card_id).await?;
        let mut anki = Value::Null;
        if DELIVERED.contains(&status_of(&c)) {
            hooks.prog("Updating Anki", 1, 1, Some(&lbl));
            anki = self.update_anki_audio(&mut new, old.as_deref()).await?;
        }
        Ok(Some(CardResult {
            card: new,
            anki,
            error: None,
        }))
    }

    /// A short TTS sample for Settings "Play sample". Cancel discards without saving.
    pub async fn generate_tts_sample(
        &self,
        language: &str,
        voice: Option<&str>,
        instruction: Option<&str>,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<Value>> {
        let u = self.resolve(us).await?;
        if !LANGUAGES.contains(&language) {
            return Err(Error::Invalid(format!(
                "unsupported language {}",
                py::repr(language)
            )));
        }
        let tts_model = u.tts_model();
        let v = py::strip(&voice.map_or_else(|| u.tts_voice(Some(language)), str::to_string))
            .to_string();
        let instr = py::strip(
            &instruction.map_or_else(|| u.tts_voice_instruction(Some(language)), str::to_string),
        )
        .to_string();
        if tts_model.is_empty() || v.is_empty() {
            return Err(Error::Invalid(format!(
                "TTS model and voice must be set for {}",
                py::repr(language)
            )));
        }
        let sample_text = sample(language).or_else(|| sample("en")).unwrap_or("");
        let item = format!("{} / {v}", language.to_uppercase());
        hooks.prog("Generating sample", 0, 1, Some(&item));
        let mp3 = self
            .tts_synthesize(sample_text, language, &v, &instr, &tts_model, &u)
            .await?;
        if hooks.is_cancelled() {
            return Ok(None);
        }
        let key = sha1_of(&format!("{language}|{tts_model}|{v}|{instr}|{sample_text}"));
        let fname = format!("sample_{language}_{}.mp3", &key[..10]);
        let out_dir = self.s.audio_dir().join("_samples");
        tokio::fs::create_dir_all(&out_dir).await?;
        let tmp = out_dir.join(format!("{fname}.tmp"));
        tokio::fs::write(&tmp, &mp3).await?;
        tokio::fs::rename(&tmp, out_dir.join(&fname)).await?;
        hooks.prog("Generating sample", 1, 1, Some(&item));
        Ok(Some(json!({
            "url": format!("/api/tts/samples/{fname}"), "filename": fname, "language": language, "voice": v,
        })))
    }

    /// Anki note id of a delivered card. Cards imported via .apkg have none: find the note by deck +
    /// Expression + exact Text and remember it. Only an unambiguous single match is accepted.
    async fn resolve_note_id(&self, c: &mut Row_) -> Result<std::result::Result<i64, Value>> {
        if let Some(nid) = c
            .get("anki_note_id")
            .and_then(Value::as_i64)
            .filter(|n| *n != 0)
        {
            return Ok(Ok(nid));
        }
        let Some(anki) = &self.anki else {
            return Ok(Err(
                json!({"updated": false, "error": "AnkiConnect not configured"}),
            ));
        };
        let (Some(deck), Some(expr), Some(text)) = (
            non_empty(c, "deck"),
            non_empty(c, "expression"),
            non_empty(c, "text"),
        ) else {
            return Ok(Err(
                json!({"updated": false, "reason": "card has no deck/expression/text to look the note up by"}),
            ));
        };
        let ids = match anki.find_note_ids(deck, expr, text).await {
            Ok(ids) => ids,
            Err(e) => return Ok(Err(json!({"updated": false, "error": e.0}))),
        };
        let cid = id_of(c);
        if ids.len() != 1 {
            let why = if ids.is_empty() {
                "no matching note found in Anki (not imported yet?)".to_string()
            } else {
                format!(
                    "{} Anki notes match this card; not updating (ambiguous)",
                    ids.len()
                )
            };
            self.log(ev(cid, "anki_lookup_failed", None, None, Some(why.clone())))
                .await?;
            return Ok(Err(json!({"updated": false, "reason": why})));
        }
        let nid = ids[0];
        self.store
            .update_card(cid, vec![("anki_note_id", Value::from(nid))])
            .await?;
        self.log(ev(
            cid,
            "anki_note_found",
            None,
            Some(nid.to_string()),
            None,
        ))
        .await?;
        c.insert("anki_note_id".into(), Value::from(nid));
        Ok(Ok(nid))
    }

    fn anki_err(msg: &str) -> String {
        // AnkiConnect refuses writes to a note open in the editor/browser
        if msg.contains("Close the affected editor") {
            return "this note is open in Anki's editor or Browser. Close it (or select another note), \
                    then click \"Resend to Anki\""
                .into();
        }
        msg.into()
    }

    async fn read_b64(&self, name: &str) -> std::result::Result<String, String> {
        let p = self.audio_path(name);
        tokio::fs::read(&p)
            .await
            .map(|d| base64::engine::general_purpose::STANDARD.encode(d))
            .map_err(|e| os_error(&e, &p))
    }

    /// Re-send NOTE (+ Audio, if the card has valid audio) to the card's Anki note. No LLM / TTS call.
    pub async fn resend_to_anki(&self, card_id: i64) -> Result<CardResult> {
        let mut c = self.card(card_id).await?;
        if !DELIVERED.contains(&status_of(&c)) {
            return Err(Error::Invalid(
                "only sent or exported cards are in Anki".into(),
            ));
        }
        let nid = match self.resolve_note_id(&mut c).await? {
            Ok(n) => n,
            Err(fail) => {
                return Ok(CardResult {
                    card: c,
                    anki: fail,
                    error: None,
                });
            }
        };
        let us = self.us().await?;
        let mut fields = Map::new();
        fields.insert(
            "NOTE".into(),
            Value::from(get_str(&c, "note").unwrap_or("")),
        );
        let audio = us.tts_enabled(get_str(&c, "language")) && self.audio_valid(&c, &us);
        let r: std::result::Result<(), String> = async {
            let anki = self
                .anki
                .as_ref()
                .ok_or_else(|| "AnkiConnect not configured".to_string())?;
            if audio {
                let af = get_str(&c, "audio_file").unwrap_or("");
                let data = self.read_b64(af).await?;
                anki.invoke("storeMediaFile", json!({"filename": af, "data": data}))
                    .await
                    .map_err(|e| e.0)?;
                fields.insert("Audio".into(), Value::from(format!("[sound:{af}]")));
            }
            anki.invoke(
                "updateNoteFields",
                json!({"note": {"id": nid, "fields": fields}}),
            )
            .await
            .map_err(|e| e.0)?;
            Ok(())
        }
        .await;
        if let Err(e) = r {
            self.log(ev(
                card_id,
                "resend_anki_failed",
                None,
                None,
                Some(e.clone()),
            ))
            .await?;
            return Ok(CardResult {
                card: c,
                anki: json!({"updated": false, "error": Self::anki_err(&e)}),
                error: None,
            });
        }
        let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
        self.log(ev(
            card_id,
            "resend_anki_ok",
            None,
            None,
            Some(keys.join(",")),
        ))
        .await?;
        Ok(CardResult {
            card: self.card(card_id).await?,
            anki: json!({"updated": true, "audio": audio}),
            error: None,
        })
    }

    async fn update_anki_audio(&self, c: &mut Row_, old_name: Option<&str>) -> Result<Value> {
        let nid = match self.resolve_note_id(c).await? {
            Ok(n) => n,
            Err(fail) => return Ok(fail),
        };
        let cid = id_of(c);
        let name = get_str(c, "audio_file").unwrap_or("").to_string();
        let Some(anki) = &self.anki else {
            return Ok(json!({"updated": false, "error": "AnkiConnect not configured"}));
        };
        let r: std::result::Result<(), String> = async {
            let data = self.read_b64(&name).await?;
            anki.invoke("storeMediaFile", json!({"filename": name, "data": data}))
                .await
                .map_err(|e| e.0)?;
            anki.invoke(
                "updateNoteFields",
                json!({"note": {"id": nid, "fields": {"Audio": format!("[sound:{name}]")}}}),
            )
            .await
            .map_err(|e| e.0)?;
            Ok(())
        }
        .await;
        if let Err(e) = r {
            self.log(ev(cid, "audio_anki_failed", None, None, Some(e.clone())))
                .await?;
            return Ok(json!({"updated": false, "error": Self::anki_err(&e)}));
        }
        self.log(ev(
            cid,
            "audio_anki_updated",
            old_name.map(str::to_string),
            Some(name.clone()),
            None,
        ))
        .await?;
        if let Some(old) = old_name.filter(|o| !o.is_empty() && *o != name) {
            // best-effort: leftover media is harmless
            let _ = anki
                .invoke("deleteMediaFile", json!({"filename": old}))
                .await;
        }
        Ok(json!({"updated": true}))
    }

    /// Split cards into pushable ones (with `audio_file` only if valid) and (card, reason) refusals.
    async fn audio_ready(
        &self,
        cards: Vec<Row_>,
        u: &UserSettings,
        hooks: &Hooks,
    ) -> Result<(Vec<Row_>, Vec<(Row_, String)>)> {
        let (mut ok, mut bad) = (Vec::new(), Vec::new());
        let total = cards.len();
        for (idx, mut c) in cards.into_iter().enumerate() {
            let lang = get_str(&c, "language").map(str::to_string);
            if u.tts_enabled(lang.as_deref()) && !self.audio_valid(&c, u) {
                let cid = id_of(&c);
                hooks.prog("Preparing audio", idx, total, Some(&label(&c, cid)));
                c = self.ensure_audio(cid, false, Some(u.clone())).await?;
                if !self.audio_valid(&c, u) {
                    let why = format!(
                        "audio missing: {}",
                        non_empty(&c, "audio_error").unwrap_or("not generated")
                    );
                    bad.push((c, why));
                    continue;
                }
            }
            let lang = get_str(&c, "language").map(str::to_string);
            if !u.tts_enabled(lang.as_deref()) || !self.audio_valid(&c, u) {
                c.insert("audio_file".into(), Value::Null);
            }
            ok.push(c);
        }
        Ok((ok, bad))
    }

    // ---- helpers ----

    pub async fn backup(&self, reason: &str) -> Result<()> {
        let db = self.s.db_path();
        if db.to_string_lossy() != ":memory:" && db.exists() {
            make_backup(&db, &self.s.backup_dir(), self.s.store.backup_keep, reason).await?;
        }
        Ok(())
    }

    pub fn build_tags(note: &Row_) -> Vec<String> {
        let source = get_str(note, "source").unwrap_or("");
        let kind = source_kind(source);
        let mut tags = vec!["auto".to_string(), format!("src::{kind}")];
        if kind != "sheets"
            && let Some(t) = non_empty(note, "book_title")
        {
            tags.push(format!("book::{}", slugify(t)));
        }
        tags
    }

    fn request(note: &Row_, u: &UserSettings) -> GenerationRequest {
        let parent = note
            .get("raw")
            .filter(|r| py::truthy(r))
            .and_then(|r| r.get("parent"))
            .filter(|p| py::truthy(p));
        let s = |k: &str| get_str(note, k).map(str::to_string);
        GenerationRequest {
            text: s("text").unwrap_or_default(),
            source: s("source").unwrap_or_default(),
            book_title: s("book_title"),
            author: s("author"),
            zotero_language: parent
                .and_then(|p| p.get("language"))
                .and_then(Value::as_str)
                .map(str::to_string),
            language_hint: s("language_hint"),
            instruction: s("instruction"),
            details_languages: Some(u.details_languages()),
            ..Default::default()
        }
    }

    fn card_fields(
        &self,
        note: &Row_,
        g: &GeneratedCard,
        u: &UserSettings,
    ) -> Vec<(&'static str, Value)> {
        let deck = u.deck(Some(&g.language));
        let gd = g.grammar_value();
        // the model may ignore "only for enabled languages": gate in code too
        let details = g
            .details
            .as_ref()
            .filter(|d| !d.is_empty() && u.details_enabled(Some(&g.language)))
            .map(|d| d.to_value());
        let source = get_str(note, "source").unwrap_or("");
        let note_html = build_note(
            &g.expression,
            g.is_base_form,
            Some(&gd),
            source,
            get_str(note, "book_title"),
            get_str(note, "author"),
            details.as_ref(),
        );
        let conf = serde_json::to_value(g.language_confidence).unwrap_or(Value::Null);
        vec![
            ("language", Value::from(g.language.clone())),
            ("language_confidence", conf),
            ("language_reason", Value::from(g.language_reason.clone())),
            ("text", Value::from(g.text.clone())),
            ("expression", Value::from(g.expression.clone())),
            ("form_used", Value::from(g.form_used.clone())),
            ("is_base_form", Value::from(i64::from(g.is_base_form))),
            ("grammar", gd),
            ("translation", Value::from(g.translation.clone())),
            ("hint", Value::from(g.hint.clone())),
            ("note", Value::from(note_html)),
            ("details", details.unwrap_or(Value::Null)),
            ("details_stale", Value::from(0)),
            ("tags", json!(Self::build_tags(note))),
            ("deck", opt(deck.as_deref())),
            ("meaning_gloss_ru", Value::from(g.meaning_gloss_ru.clone())),
            ("model", Value::from(self.generator.model(u))),
            (
                "prompt_version",
                Value::from(self.generator.prompt_version(u)),
            ),
        ]
    }

    async fn known(
        &self,
        language: &str,
        expression: &str,
        deck: Option<&str>,
        exclude: Option<i64>,
    ) -> Result<bool> {
        if self.store.is_known(language, expression, exclude).await? {
            return Ok(true);
        }
        if let (Some(anki), Some(deck)) = (&self.anki, deck.filter(|d| !d.is_empty())) {
            return Ok(anki.known_in_anki(deck, expression).await);
        }
        Ok(false)
    }

    async fn source_note(&self, id: &str) -> Result<Row_> {
        self.store
            .get_source_note(id)
            .await?
            .ok_or_else(|| Error::Internal(format!("source note {} not found", py::repr(id))))
    }

    // ---- sync ----

    pub async fn fetch_all(&self, hooks: &Hooks) -> Result<Value> {
        let mut report = Map::new();
        let total = self.sources.len();
        for (idx, (name, src)) in self.sources.iter().enumerate() {
            if hooks.is_cancelled() {
                break;
            }
            hooks.prog("Fetching sources", idx, total, Some(name));
            let (ok, why) = src.health().await;
            if !ok {
                report.insert(name.clone(), json!({"skipped": why}));
                continue;
            }
            // a failing source must not block the others
            let r: std::result::Result<Value, String> = async {
                let st = self
                    .store
                    .get_sync_state(name)
                    .await
                    .map_err(|e| e.to_string())?;
                let res = src
                    .fetch(get_str(&st, "updated_after"))
                    .await
                    .map_err(|e| e.0)?;
                let new = self
                    .store
                    .upsert_source_notes(&res.notes)
                    .await
                    .map_err(|e| e.to_string())?;
                self.store
                    .set_sync_state(name, res.cursor.as_deref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(json!({"fetched": res.notes.len(), "new": new}))
            }
            .await;
            report.insert(name.clone(), r.unwrap_or_else(|e| json!({"error": e})));
            hooks.prog("Fetching sources", idx + 1, total, Some(name));
        }
        Ok(Value::Object(report))
    }

    pub async fn sync(&self, hooks: &Hooks, us: Option<UserSettings>) -> Result<Value> {
        let u = self.resolve(us).await?;
        self.backup("sync").await?;
        let mut report = Map::new();
        report.insert("sources".into(), self.fetch_all(hooks).await?);
        if hooks.is_cancelled() {
            let remaining = self.store.pending_notes(1_000_000).await?.len();
            report.extend(
                json!({"generated": 0, "failed": 0, "unsupported": 0, "remaining_pending": remaining,
                       "cancelled": true})
                .as_object()
                .cloned()
                .unwrap_or_default(),
            );
            return Ok(Value::Object(report));
        }
        let supported = u.supported_languages();
        self.store.requeue_unsupported(&supported).await?;
        let notes = self
            .store
            .pending_notes(self.s.sync.max_cards_per_sync)
            .await?;
        let total = notes.len();
        let (mut made, mut failed, mut unsupported) = (0, 0, 0);
        let mut was_cancelled = false;
        for (idx, n) in notes.iter().enumerate() {
            if hooks.is_cancelled() {
                was_cancelled = true;
                break;
            }
            let text = get_str(n, "text").unwrap_or("");
            let nid = get_str(n, "id").unwrap_or("").to_string();
            hooks.prog("Generating", idx, total, Some(text));
            let g = match self.generator.generate(&Self::request(n, &u), &u).await {
                Ok(g) => g,
                Err(GenerationError(e)) => {
                    self.store
                        .insert_card(vec![
                            ("source_note_id", Value::from(nid.clone())),
                            ("kind", Value::from(card_kind::INITIAL)),
                            ("status", Value::from(card_status::FAILED)),
                            ("error", Value::from(e)),
                            ("model", Value::from(self.generator.model(&u))),
                            (
                                "prompt_version",
                                Value::from(self.generator.prompt_version(&u)),
                            ),
                        ])
                        .await?;
                    self.store
                        .set_note_status(&nid, note_status::GENERATED, Some("generation failed"))
                        .await?;
                    failed += 1;
                    hooks.prog("Generating", idx + 1, total, Some(text));
                    continue;
                }
            };
            if !supported.contains(&g.language) {
                self.store
                    .set_note_status(
                        &nid,
                        note_status::UNSUPPORTED,
                        Some(&format!("language:{}", g.language)),
                    )
                    .await?;
                unsupported += 1;
                hooks.prog("Generating", idx + 1, total, Some(text));
                continue;
            }
            let f = self.card_fields(n, &g, &u);
            let deck = f
                .iter()
                .find(|(k, _)| *k == "deck")
                .and_then(|(_, v)| v.as_str().map(str::to_string));
            let known = self
                .known(&g.language, &g.expression, deck.as_deref(), None)
                .await?;
            let mut fields = vec![
                ("source_note_id", Value::from(nid.clone())),
                ("kind", Value::from(card_kind::INITIAL)),
                ("status", Value::from(card_status::GENERATED)),
                ("already_known", Value::from(i64::from(known))),
            ];
            fields.extend(f);
            self.store.insert_card(fields).await?;
            self.store
                .set_note_status(&nid, note_status::GENERATED, None)
                .await?;
            made += 1;
            hooks.prog("Generating", idx + 1, total, Some(text));
        }
        if !was_cancelled && hooks.is_cancelled() {
            was_cancelled = true;
        }
        let remaining = self.store.pending_notes(1_000_000).await?.len();
        report.insert("generated".into(), json!(made));
        report.insert("failed".into(), json!(failed));
        report.insert("unsupported".into(), json!(unsupported));
        report.insert("remaining_pending".into(), json!(remaining));
        report.insert("cancelled".into(), json!(was_cancelled));
        Ok(Value::Object(report))
    }

    // ---- card actions ----

    pub async fn approve(
        &self,
        ids: &[i64],
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Value> {
        let u = self.resolve(us).await?;
        let mut done: Vec<i64> = Vec::new();
        let mut refused = Map::new();
        let mut audio_errors = Map::new();
        let total = ids.len();
        let mut was_cancelled = false;
        for (idx, &i) in ids.iter().enumerate() {
            if hooks.is_cancelled() {
                was_cancelled = true;
                break;
            }
            let c = self.store.get_card(i).await?;
            let lbl = c.as_ref().map_or_else(|| format!("#{i}"), |c| label(c, i));
            hooks.prog("Approving", idx, total, Some(&lbl));
            let Some(mut c) =
                c.filter(|c| [card_status::GENERATED, card_status::FAILED].contains(&status_of(c)))
            else {
                refused.insert(i.to_string(), json!("not approvable"));
                hooks.prog("Approving", idx + 1, total, Some(&lbl));
                continue;
            };
            let errs = validate_card(&c);
            if !errs.is_empty() {
                refused.insert(i.to_string(), json!(errs.join("; ")));
                hooks.prog("Approving", idx + 1, total, Some(&lbl));
                continue;
            }
            let lang = get_str(&c, "language").map(str::to_string);
            let Some(deck) = u.deck(lang.as_deref()) else {
                refused.insert(i.to_string(), json!("no deck for language"));
                hooks.prog("Approving", idx + 1, total, Some(&lbl));
                continue;
            };
            if get_str(&c, "deck") != Some(deck.as_str()) {
                self.store
                    .update_card(i, vec![("deck", Value::from(deck))])
                    .await?;
                c = self.card(i).await?;
            }
            if truthy(&c, "details_stale") && u.details_enabled(lang.as_deref()) {
                hooks.prog("Approving", idx, total, Some(&format!("notes for {lbl}")));
                // stale notes must never reach Anki
                let err = match self
                    .regenerate_details(i, &Hooks::none(), Some(u.clone()))
                    .await
                {
                    Ok(Some(r)) => r.error,
                    Ok(None) => Some("cancelled".into()),
                    Err(Error::Invalid(m)) => Some(m),
                    Err(e) => return Err(e),
                };
                if let Some(err) = err.filter(|e| !e.is_empty()) {
                    refused.insert(
                        i.to_string(),
                        json!(format!(
                            "notes are stale and could not be regenerated: {err}"
                        )),
                    );
                    hooks.prog("Approving", idx + 1, total, Some(&lbl));
                    continue;
                }
            }
            self.store
                .update_card(
                    i,
                    vec![
                        ("status", Value::from(card_status::APPROVED)),
                        ("error", Value::Null),
                    ],
                )
                .await?;
            done.push(i);
            // approval never fails because of TTS; the error is shown on the card
            if u.tts_enabled(lang.as_deref()) {
                hooks.prog("Approving", idx, total, Some(&format!("audio for {lbl}")));
            }
            match self.ensure_audio(i, false, Some(u.clone())).await {
                Ok(r) => {
                    if let Some(e) = non_empty(&r, "audio_error") {
                        audio_errors.insert(i.to_string(), json!(e));
                    }
                }
                Err(e) => {
                    audio_errors.insert(i.to_string(), json!(e.to_string()));
                }
            }
            hooks.prog("Approving", idx + 1, total, Some(&lbl));
        }
        if !was_cancelled && hooks.is_cancelled() {
            was_cancelled = true;
        }
        Ok(
            json!({"approved": done, "refused": refused, "audio_errors": audio_errors,
                  "cancelled": was_cancelled}),
        )
    }

    pub async fn reject(&self, card_id: i64) -> Result<()> {
        let c = self.card(card_id).await?;
        self.store
            .update_card(
                card_id,
                vec![("status", Value::from(card_status::REJECTED))],
            )
            .await?;
        let snid = get_str(&c, "source_note_id").unwrap_or("").to_string();
        let live = self
            .store
            .query(
                "SELECT 1 FROM cards WHERE source_note_id=? AND status!='rejected'",
                &[Value::from(snid.clone())],
            )
            .await?;
        if live.is_empty() {
            self.store
                .set_note_status(&snid, note_status::REJECTED, Some("all cards rejected"))
                .await?;
        }
        Ok(())
    }

    pub async fn unreject(&self, card_id: i64) -> Result<()> {
        let c = self.card(card_id).await?;
        self.store
            .update_card(
                card_id,
                vec![("status", Value::from(card_status::GENERATED))],
            )
            .await?;
        let snid = get_str(&c, "source_note_id").unwrap_or("");
        self.store
            .set_note_status(snid, note_status::GENERATED, Some("unrejected"))
            .await?;
        Ok(())
    }

    pub async fn edit(&self, card_id: i64, body: &Map<String, Value>) -> Result<Row_> {
        const ALLOWED: [&str; 10] = [
            "text",
            "expression",
            "form_used",
            "is_base_form",
            "grammar",
            "translation",
            "hint",
            "note",
            "language",
            "meaning_gloss_ru",
        ];
        let mut fields: Map<String, Value> = body
            .iter()
            .filter(|(k, _)| ALLOWED.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let c = self.card(card_id).await?;
        if let Some(v) = fields.get_mut("is_base_form") {
            *v = Value::from(i64::from(py::truthy(v)));
        }
        let mut merged = c.clone();
        for (k, v) in &fields {
            merged.insert(k.clone(), v.clone());
        }
        if let Some(t) = fields.get("text")
            && Some(t) != c.get("text")
        {
            // sentence changed: notes no longer match; user regenerates them
            fields.insert("details_stale".into(), Value::from(1));
        }
        if !fields.contains_key("note")
            && ["expression", "is_base_form", "grammar"]
                .iter()
                .any(|k| fields.contains_key(*k))
        {
            let us = self.us().await?;
            let note = self.note_for(&merged, NoteDetails::Stored, &us).await?;
            fields.insert("note".into(), Value::from(note));
        }
        if let Some(lang) = fields.get("language").cloned() {
            let deck = self.us().await?.deck(lang.as_str());
            fields.insert("deck".into(), opt(deck.as_deref()));
        }
        if [card_status::APPROVED, card_status::FAILED].contains(&status_of(&c)) {
            // edits require re-approval
            fields.insert("status".into(), Value::from(card_status::GENERATED));
        }
        let f: Vec<(&str, Value)> = fields
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        self.store.update_card(card_id, f).await?;
        let mut card = self.card(card_id).await?;
        let errs = validate_card(&card);
        card.insert("validation_errors".into(), json!(errs));
        Ok(card)
    }

    /// NOTE HTML for a card row.
    async fn note_for(&self, c: &Row_, details: NoteDetails, u: &UserSettings) -> Result<String> {
        let n = self
            .source_note(get_str(c, "source_note_id").unwrap_or(""))
            .await?;
        let mut details = match details {
            NoteDetails::Stored => c.get("details").cloned().filter(|d| !d.is_null()),
            NoteDetails::Given(d) => d,
        };
        let lang = get_str(c, "language");
        if !u.details_enabled(lang) {
            details = None;
        }
        Ok(build_note(
            get_str(c, "expression").unwrap_or(""),
            truthy(c, "is_base_form"),
            c.get("grammar").filter(|g| !g.is_null()),
            get_str(&n, "source").unwrap_or(""),
            get_str(&n, "book_title"),
            get_str(&n, "author"),
            details.as_ref(),
        ))
    }

    /// New grammar/word notes for the *unchanged* sentence; rebuilds NOTE, keeps approval.
    /// Cancel discards the result without modifying DB or Anki.
    pub async fn regenerate_details(
        &self,
        card_id: i64,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<CardResult>> {
        let u = self.resolve(us).await?;
        let c = self.card(card_id).await?;
        if !regen_ok_status(&c, true) {
            return Err(Error::Invalid(
                "notes can only be regenerated for generated, approved, failed, exported or sent cards".into(),
            ));
        }
        let lang = get_str(&c, "language");
        if !u.details_enabled(lang) {
            return Err(Error::Invalid(format!(
                "details are not enabled for language {}",
                py::repr_opt(lang)
            )));
        }
        let lbl = label(&c, card_id);
        hooks.prog("Regenerating notes", 0, 1, Some(&lbl));
        let d = match self.generator.generate_details(&c, &u).await {
            Ok(d) => d,
            Err(GenerationError(e)) => {
                if hooks.is_cancelled() {
                    return Ok(None);
                }
                self.log(ev(card_id, "details_failed", None, None, Some(e.clone())))
                    .await?;
                return Ok(Some(CardResult {
                    card: self.card(card_id).await?,
                    anki: Value::Null,
                    error: Some(e),
                }));
            }
        };
        if hooks.is_cancelled() {
            return Ok(None);
        }
        let details = d.map(|d| d.to_value());
        let note = self
            .note_for(&c, NoteDetails::Given(details.clone()), &u)
            .await?;
        let empty = details.as_ref().is_none_or(|d| !py::truthy(d));
        self.store
            .update_card(
                card_id,
                vec![
                    ("details", details.unwrap_or(Value::Null)),
                    ("details_stale", Value::from(0)),
                    ("note", Value::from(note)),
                ],
            )
            .await?;
        self.log(ev(
            card_id,
            "details_regenerated",
            None,
            None,
            Some(if empty { "empty" } else { "ok" }.into()),
        ))
        .await?;
        let mut card = self.card(card_id).await?;
        let mut anki = Value::Null;
        if DELIVERED.contains(&status_of(&c)) {
            hooks.prog("Updating Anki", 1, 1, Some(&lbl));
            anki = self.update_anki_note(&mut card).await?;
        }
        Ok(Some(CardResult {
            card,
            anki,
            error: None,
        }))
    }

    /// Push the rebuilt NOTE to an already-sent note (overwrites NOTE as edited in Anki).
    async fn update_anki_note(&self, c: &mut Row_) -> Result<Value> {
        let nid = match self.resolve_note_id(c).await? {
            Ok(n) => n,
            Err(fail) => return Ok(fail),
        };
        let cid = id_of(c);
        let Some(anki) = &self.anki else {
            return Ok(json!({"updated": false, "error": "AnkiConnect not configured"}));
        };
        let note = get_str(c, "note").unwrap_or("");
        if let Err(AnkiConnectError(e)) = anki
            .invoke(
                "updateNoteFields",
                json!({"note": {"id": nid, "fields": {"NOTE": note}}}),
            )
            .await
        {
            self.log(ev(cid, "details_anki_failed", None, None, Some(e.clone())))
                .await?;
            return Ok(json!({"updated": false, "error": Self::anki_err(&e)}));
        }
        self.log(ev(cid, "details_anki_updated", None, None, None))
            .await?;
        Ok(json!({"updated": true}))
    }

    pub async fn regenerate(
        &self,
        card_id: i64,
        instruction: Option<&str>,
        language: Option<&str>,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<Row_>> {
        let u = self.resolve(us).await?;
        let c = self.card(card_id).await?;
        let n = self
            .source_note(get_str(&c, "source_note_id").unwrap_or(""))
            .await?;
        let mut req = Self::request(&n, &u);
        req.regen_instruction = instruction.map(str::to_string);
        req.force_language = language.map(str::to_string);
        let kind = get_str(&c, "kind").unwrap_or("");
        let c_lang = get_str(&c, "language").unwrap_or("");
        let c_expr = get_str(&c, "expression").unwrap_or("");
        if kind == card_kind::NEW_FORM {
            req.lemma = get_str(&c, "expression").map(str::to_string);
            req.excluded_forms = self.store.forms_used(c_lang, c_expr).await?;
        } else if kind == card_kind::ANOTHER_MEANING {
            let own = get_str(&c, "meaning_gloss_ru");
            req.excluded_meanings = self
                .store
                .meanings_used(c_lang, c_expr)
                .await?
                .into_iter()
                .filter(|m| Some(m.as_str()) != own)
                .collect();
        }
        let item = match non_empty(&c, "expression") {
            Some(e) => e.to_string(),
            None => get_str(&n, "text").unwrap_or("").to_string(),
        };
        hooks.prog("Regenerating", 0, 1, Some(&item));
        let g = match self.generator.generate(&req, &u).await {
            Ok(g) => g,
            Err(GenerationError(e)) => {
                if hooks.is_cancelled() {
                    return Ok(None);
                }
                self.store
                    .update_card(
                        card_id,
                        vec![
                            ("status", Value::from(card_status::FAILED)),
                            ("error", Value::from(e)),
                        ],
                    )
                    .await?;
                return Ok(Some(self.card(card_id).await?));
            }
        };
        if hooks.is_cancelled() {
            return Ok(None);
        }
        if !u.supported_languages().contains(&g.language) {
            self.store
                .update_card(
                    card_id,
                    vec![
                        ("language", Value::from(g.language.clone())),
                        ("deck", Value::Null),
                        ("status", Value::from(card_status::GENERATED)),
                        (
                            "error",
                            Value::from(format!("unsupported language {}", g.language)),
                        ),
                    ],
                )
                .await?;
            return Ok(Some(self.card(card_id).await?));
        }
        let f = self.card_fields(&n, &g, &u);
        let known = if kind == card_kind::INITIAL {
            let deck = f
                .iter()
                .find(|(k, _)| *k == "deck")
                .and_then(|(_, v)| v.as_str().map(str::to_string));
            self.known(&g.language, &g.expression, deck.as_deref(), Some(card_id))
                .await?
        } else {
            false
        };
        let mut fields = vec![
            ("status", Value::from(card_status::GENERATED)),
            ("error", Value::Null),
            ("already_known", Value::from(i64::from(known))),
            ("regen_instruction", opt(instruction)),
        ];
        fields.extend(f);
        self.store.update_card(card_id, fields).await?;
        Ok(Some(self.card(card_id).await?))
    }

    pub async fn change_language(
        &self,
        card_id: i64,
        language: &str,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<Row_>> {
        self.regenerate(card_id, None, Some(language), hooks, us)
            .await
    }

    pub async fn add_child(
        &self,
        card_id: i64,
        kind: &str,
        hooks: &Hooks,
        us: Option<UserSettings>,
    ) -> Result<Option<Row_>> {
        let u = self.resolve(us).await?;
        let parent = self.card(card_id).await?;
        let n = self
            .source_note(get_str(&parent, "source_note_id").unwrap_or(""))
            .await?;
        let lang = get_str(&parent, "language").unwrap_or("").to_string();
        let expr = get_str(&parent, "expression").unwrap_or("").to_string();
        let mut req = Self::request(&n, &u);
        req.force_language = get_str(&parent, "language").map(str::to_string);
        req.lemma = get_str(&parent, "expression").map(str::to_string);
        if kind == card_kind::NEW_FORM {
            let mut forms: std::collections::BTreeSet<String> = self
                .store
                .forms_used(&lang, &expr)
                .await?
                .into_iter()
                .collect();
            if let Some(f) = get_str(&parent, "form_used") {
                forms.insert(f.to_string());
            }
            req.excluded_forms = forms.into_iter().collect();
        } else {
            req.excluded_meanings = self.store.meanings_used(&lang, &expr).await?;
        }
        hooks.prog("Generating", 0, 1, Some(&expr));
        let snid = get_str(&n, "id").unwrap_or("").to_string();
        let g = match self.generator.generate(&req, &u).await {
            Ok(g) => g,
            Err(GenerationError(e)) => {
                if hooks.is_cancelled() {
                    return Ok(None);
                }
                let cid = self
                    .store
                    .insert_card(vec![
                        ("source_note_id", Value::from(snid)),
                        ("parent_card_id", Value::from(card_id)),
                        ("kind", Value::from(kind)),
                        ("status", Value::from(card_status::FAILED)),
                        (
                            "language",
                            parent.get("language").cloned().unwrap_or(Value::Null),
                        ),
                        (
                            "expression",
                            parent.get("expression").cloned().unwrap_or(Value::Null),
                        ),
                        ("error", Value::from(e)),
                    ])
                    .await?;
                return Ok(Some(self.card(cid).await?));
            }
        };
        if hooks.is_cancelled() {
            return Ok(None);
        }
        let mut fields = vec![
            ("source_note_id", Value::from(snid)),
            ("parent_card_id", Value::from(card_id)),
            ("kind", Value::from(kind)),
            ("status", Value::from(card_status::GENERATED)),
            ("already_known", Value::from(0)),
        ];
        fields.extend(self.card_fields(&n, &g, &u));
        let cid = self.store.insert_card(fields).await?;
        Ok(Some(self.card(cid).await?))
    }

    // ---- push / export ----

    pub async fn push(&self, hooks: &Hooks, us: Option<UserSettings>) -> Result<Value> {
        let u = self.resolve(us).await?;
        let Some(anki) = &self.anki else {
            return Err(AnkiConnectError("AnkiConnect not configured".into()).into());
        };
        hooks.prog("Checking Anki", 0, 0, None);
        let problems = anki.check(&u).await;
        if !problems.is_empty() {
            return Err(AnkiConnectError(problems.join("; ")).into());
        }
        self.backup("push").await?;
        let mut cards = self
            .store
            .list_cards(Some(card_status::APPROVED), None)
            .await?;
        cards.extend(
            self.store
                .list_cards(Some(card_status::FAILED), None)
                .await?
                .into_iter()
                .filter(|c| truthy(c, "text") && validate_card(c).is_empty()),
        );
        let (cards, no_audio) = self.audio_ready(cards, &u, hooks).await?;
        // not pushed: the user can fix it with "Regenerate audio"
        for (c, why) in &no_audio {
            self.store
                .update_card(
                    id_of(c),
                    vec![
                        ("status", Value::from(card_status::FAILED)),
                        ("error", Value::from(why.clone())),
                    ],
                )
                .await?;
        }
        let progress = |done: usize, total: usize, c: &Row_| {
            hooks.prog("Pushing to Anki", done, total, Some(&label(c, id_of(c))));
        };
        let results = anki.push(&cards, &u, Some(&progress)).await?;
        let (mut sent, mut failed) = (0, no_audio.len());
        for r in results {
            if r.ok {
                let c = self.card(r.card_id).await?;
                self.store
                    .update_card(
                        r.card_id,
                        vec![
                            ("status", Value::from(card_status::SENT)),
                            (
                                "anki_note_id",
                                r.anki_note_id.map_or(Value::Null, Value::from),
                            ),
                            ("error", Value::Null),
                        ],
                    )
                    .await?;
                self.store
                    .set_note_status(
                        get_str(&c, "source_note_id").unwrap_or(""),
                        note_status::DONE,
                        None,
                    )
                    .await?;
                sent += 1;
            } else {
                self.store
                    .update_card(
                        r.card_id,
                        vec![
                            ("status", Value::from(card_status::FAILED)),
                            ("error", opt(r.error.as_deref())),
                        ],
                    )
                    .await?;
                failed += 1;
            }
        }
        Ok(json!({"sent": sent, "failed": failed}))
    }

    pub async fn export_apkg(&self, hooks: &Hooks, us: Option<UserSettings>) -> Result<Value> {
        let u = self.resolve(us).await?;
        let Some(anki) = &self.anki else {
            return Err(AnkiConnectError("templates need AnkiConnect once".into()).into());
        };
        hooks.prog("Reading Anki templates", 0, 0, None);
        let (templates, css) = anki.model_templates().await?;
        let mut sink = ApkgSink::new(self.s.clone(), Some(templates), css);
        let approved = self
            .store
            .list_cards(Some(card_status::APPROVED), None)
            .await?;
        let (cards, no_audio) = self.audio_ready(approved, &u, hooks).await?;
        for (c, why) in &no_audio {
            self.store
                .update_card(
                    id_of(c),
                    vec![
                        ("status", Value::from(card_status::FAILED)),
                        ("error", Value::from(why.clone())),
                    ],
                )
                .await?;
        }
        if cards.is_empty() {
            return Ok(json!({"exported": 0, "failed": no_audio.len()}));
        }
        self.backup("export").await?;
        hooks.prog("Exporting .apkg", 0, cards.len(), None);
        sink.push(&cards).await?;
        for (idx, c) in cards.iter().enumerate() {
            let cid = id_of(c);
            self.store
                .update_card(cid, vec![("status", Value::from(card_status::EXPORTED))])
                .await?;
            hooks.prog(
                "Exporting .apkg",
                idx + 1,
                cards.len(),
                Some(&label(c, cid)),
            );
        }
        let path = sink
            .last_path
            .as_ref()
            .map_or_else(|| "None".to_string(), |p| p.to_string_lossy().into_owned());
        Ok(json!({"exported": cards.len(), "failed": no_audio.len(), "path": path}))
    }

    pub async fn confirm_exported(&self) -> Result<usize> {
        let cards = self
            .store
            .list_cards(Some(card_status::EXPORTED), None)
            .await?;
        for c in &cards {
            self.store
                .update_card(id_of(c), vec![("status", Value::from(card_status::SENT))])
                .await?;
            self.store
                .set_note_status(
                    get_str(c, "source_note_id").unwrap_or(""),
                    note_status::DONE,
                    None,
                )
                .await?;
        }
        Ok(cards.len())
    }
}

fn audio_done_fields(name: &str, h: &str, model: &str, voice: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("audio_file", Value::from(name)),
        ("audio_text_hash", Value::from(h)),
        ("audio_model", Value::from(model)),
        ("audio_voice", Value::from(voice)),
        ("audio_error", Value::Null),
        ("audio_at", Value::from(now())),
    ]
}

/// `languages.<lang>.deck` → `<lang>`.
fn deck_key_lang(k: &str) -> Option<&str> {
    if k.starts_with("languages.") && k.ends_with(".deck") {
        k.split('.').nth(1)
    } else {
        None
    }
}

fn invalidates_tts(k: &str) -> bool {
    k == "tts.model" || k.ends_with(".audio") || k.ends_with(".voice")
}

/// `Path(name).name`.
pub fn base_name(name: &str) -> String {
    Path::new(name)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
