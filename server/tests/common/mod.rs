//! Shared fakes and fixtures for the ported Python tests (`backend/tests/conftest.py`, `FakeSource`,
//! `FakeGen`, `FakeTTS`, `FakeAnki` and friends).
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value, json};
use tokio::sync::watch;

use anki_cloze::config::{DetailsLangCfg, Settings, TtsLangCfg};
use anki_cloze::generator::{GenerationError, GenerationRequest, Generator};
use anki_cloze::http::{HttpRequest, HttpResponse, MockTransport, SharedTransport, TransportError};
use anki_cloze::models::{Details, GeneratedCard, SourceNoteIn};
use anki_cloze::service::Hooks;
use anki_cloze::sinks::ankiconnect::AnkiConnect;
use anki_cloze::sources::{FetchResult, SourceAdapter, SourceError};
use anki_cloze::store::{Row_, Store};
use anki_cloze::tts::{SpeechRequest, Tts, TtsError};
use anki_cloze::user_settings::{UserSettings, user_settings};

pub const MP3: &[u8] = b"ID3\x04fake-mp3-bytes";

pub fn decks() -> BTreeMap<String, String> {
    [("pl", "Polish"), ("fr", "French"), ("en", "English")]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn base(tmp: &Path, db: &str) -> Settings {
    let mut s = Settings {
        root: tmp.to_path_buf(),
        ..Default::default()
    };
    s.store.db_path = tmp.join(db).to_string_lossy().into_owned();
    s.store.backup_dir = tmp.join("bk").to_string_lossy().into_owned();
    s.store.backup_keep = 3;
    s.anki.decks = decks();
    s
}

/// `conftest.settings`.
pub fn settings(tmp: &Path) -> Settings {
    let mut s = base(tmp, "t.db");
    s.readwise.pink_filter = "tag:pink|color:pink".into();
    s.zotero.annotation_type = "underline".into();
    s.gsheets
        .sheets
        .insert("pl".into(), toml::Value::String("SHEETPL".into()));
    s.generator.model = "test/model".into();
    s.generator.prompt_version = "v1".into();
    s
}

/// `tsettings` / `jsettings` / `ssettings`: fr audio on (Kore), pl/en off.
pub fn tts_settings(tmp: &Path, db: &str, gen_model: &str) -> Settings {
    let mut s = base(tmp, db);
    s.generator.model = gen_model.into();
    s.tts.model = "google/test-tts".into();
    s.tts.audio_dir = tmp.join("audio").to_string_lossy().into_owned();
    let lang = |enabled: bool, voice: &str| TtsLangCfg {
        enabled,
        voice: voice.into(),
    };
    s.tts.languages = [
        ("fr".to_string(), lang(true, "Kore")),
        ("pl".to_string(), lang(false, "")),
        ("en".to_string(), lang(false, "")),
    ]
    .into_iter()
    .collect();
    s.openrouter_api_key = "k".into();
    s
}

pub fn details_on(s: &mut Settings, langs: &[(&str, bool)]) {
    s.details.languages = langs
        .iter()
        .map(|(l, e)| (l.to_string(), DetailsLangCfg { enabled: *e }))
        .collect();
}

pub async fn store(s: &Settings) -> Arc<Store> {
    Arc::new(Store::open(&s.db_path()).await.expect("open store"))
}

pub async fn us(store: &Store, s: &Arc<Settings>) -> UserSettings {
    user_settings(store, s).await.expect("user settings")
}

pub fn note(source_id: &str, text: &str, lang: Option<&str>) -> SourceNoteIn {
    let mut n = SourceNoteIn::new("gsheets", source_id, text);
    n.language_hint = lang.map(str::to_string);
    n
}

pub fn ids(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

pub fn id(c: &Row_) -> i64 {
    c["id"].as_i64().expect("id")
}

pub fn s<'a>(c: &'a Row_, k: &str) -> &'a str {
    c.get(k).and_then(Value::as_str).unwrap_or("")
}

pub fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

pub fn none() -> Hooks {
    Hooks::none()
}

pub async fn count(store: &Store, sql: &str) -> i64 {
    let rows = store.query(sql, &[]).await.expect("query");
    rows.first()
        .and_then(|r| r.values().next())
        .and_then(Value::as_i64)
        .unwrap_or(-1)
}

pub async fn events(store: &Store, sql: &str) -> Vec<String> {
    store
        .query(sql, &[])
        .await
        .expect("query")
        .iter()
        .filter_map(|r| {
            r.values()
                .next()
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .collect()
}

// ---------------------------------------------------------------- FakeSource

pub struct FakeSource {
    pub notes: Vec<SourceNoteIn>,
}

#[async_trait]
impl SourceAdapter for FakeSource {
    fn name(&self) -> &str {
        "gsheets"
    }
    async fn fetch(&self, _u: Option<&str>) -> Result<FetchResult, SourceError> {
        Ok(FetchResult {
            notes: self.notes.clone(),
            cursor: None,
        })
    }
    async fn inspect(&self, _limit: usize) -> Result<Vec<Value>, SourceError> {
        Ok(vec![])
    }
    async fn health(&self) -> (bool, String) {
        (true, "ok".into())
    }
}

pub fn sources(notes: Vec<SourceNoteIn>) -> Vec<(String, Box<dyn SourceAdapter>)> {
    vec![(
        "gsheets".to_string(),
        Box::new(FakeSource { notes }) as Box<dyn SourceAdapter>,
    )]
}

// ---------------------------------------------------------------- FakeGen / DetGen

pub fn details_fixture() -> Value {
    json!({
        "contractions": [{"form": "qu'il", "parts": "que + il"}, {"form": "du", "parts": "de + le"}],
        "words": [{"form": "faut", "base": "falloir", "note_ru": "безличный"},
                  {"form": "problème", "base": "problème", "note_ru": "m."}],
        "construction": {"explanation_ru": "после «il faut que» — subjonctif présent."},
        "etymology": {"text_ru": "rendre ← лат. reddere", "confidence": "high"},
    })
}

/// `test_service.FakeGen`; with `det` set it behaves like `test_details.DetGen` (cards always carry details,
/// `force_language` wins, `generate_details` returns the fixture with etymology "NEW", or fails with
/// "llm down" when `det` is the string "boom"). `details_reply` stands in for a monkeypatched
/// `generate_details` on a plain FakeGen.
#[derive(Default)]
pub struct FakeGen {
    pub calls: Mutex<Vec<GenerationRequest>>,
    pub det: Mutex<Option<Value>>,
    pub details_calls: Mutex<Vec<i64>>,
    pub details_reply: Mutex<Option<Value>>,
}

impl FakeGen {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn det(det: Value) -> Arc<Self> {
        let g = Self::default();
        *g.det.lock().expect("lock") = Some(det);
        Arc::new(g)
    }

    pub fn set_det(&self, det: Value) {
        *self.det.lock().expect("lock") = Some(det);
    }

    pub fn last_call(&self) -> GenerationRequest {
        self.calls
            .lock()
            .expect("lock")
            .last()
            .cloned()
            .expect("a call")
    }

    pub fn first_call(&self) -> GenerationRequest {
        self.calls
            .lock()
            .expect("lock")
            .first()
            .cloned()
            .expect("a call")
    }

    pub fn details_calls(&self) -> Vec<i64> {
        self.details_calls.lock().expect("lock").clone()
    }

    fn card(&self, lang: &str, expr: &str, form: &str) -> GeneratedCard {
        let det = self.det.lock().expect("lock").clone();
        let mut v = json!({
            "language": lang, "language_confidence": "high", "language_reason": "r", "expression": expr,
            "form_used": form, "is_base_form": false,
            "grammar": {"gender": null, "article": null, "aspect_pair": "skakać / skoczyć"},
            "text": format!("On {{{{c1::{form}}}}}."), "translation": "Он <b>прыгнул</b>.", "hint": "",
            "meaning_gloss_ru": "прыгать",
        });
        if let Some(d) = det.filter(Value::is_object) {
            v["details"] = d;
        }
        serde_json::from_value(v).expect("GeneratedCard")
    }
}

#[async_trait]
impl Generator for FakeGen {
    fn model(&self, _us: &UserSettings) -> String {
        "fake".into()
    }
    fn prompt_version(&self, _us: &UserSettings) -> String {
        "v1".into()
    }
    async fn generate(
        &self,
        req: &GenerationRequest,
        _us: &UserSettings,
    ) -> Result<GeneratedCard, GenerationError> {
        self.calls.lock().expect("lock").push(req.clone());
        if req.text == "bad" {
            return Err(GenerationError("nope".into()));
        }
        if req.text == "xx" {
            return Ok(self.card("de", "xx", "xx"));
        }
        let ex = &req.excluded_forms;
        let mut form = if ex.iter().any(|f| f == "skakać") || ex.is_empty() {
            "skoczył"
        } else {
            "skoczę"
        };
        if !ex.is_empty() && ex.iter().any(|f| f == "skoczył") {
            form = "skoczę";
        }
        let lang = req
            .language_hint
            .clone()
            .or_else(|| req.force_language.clone())
            .unwrap_or_else(|| "pl".into());
        let mut c = self.card(&lang, "skoczyć", form);
        let is_det = self.det.lock().expect("lock").is_some();
        if is_det && let Some(fl) = &req.force_language {
            c.language = fl.clone();
        }
        Ok(c)
    }
    async fn generate_details(
        &self,
        card: &Map<String, Value>,
        _us: &UserSettings,
    ) -> Result<Option<Details>, GenerationError> {
        let det = self.det.lock().expect("lock").clone();
        if let Some(det) = det {
            self.details_calls
                .lock()
                .expect("lock")
                .push(card.get("id").and_then(Value::as_i64).unwrap_or(0));
            if det == "boom" {
                return Err(GenerationError("llm down".into()));
            }
            let mut d = details_fixture();
            d["etymology"] = json!({"text_ru": "NEW", "confidence": "high"});
            return Ok(Some(serde_json::from_value(d).expect("Details")));
        }
        if let Some(reply) = self.details_reply.lock().expect("lock").clone() {
            return Ok(Some(serde_json::from_value(reply).expect("Details")));
        }
        Err(GenerationError(
            "generate_details is not implemented".into(),
        ))
    }
    async fn health(&self) -> (bool, String) {
        (true, "ok".into())
    }
}

// ---------------------------------------------------------------- FakeTTS

/// (text, language, voice, instruction)
pub type TtsCall = (String, String, Option<String>, Option<String>);

#[derive(Default)]
pub struct FakeTts {
    /// (text, language, voice, instruction)
    pub calls: Mutex<Vec<TtsCall>>,
    pub fail: Mutex<Option<String>>,
}

impl FakeTts {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    pub fn failing(msg: &str) -> Arc<Self> {
        let t = Self::default();
        *t.fail.lock().expect("lock") = Some(msg.into());
        Arc::new(t)
    }
    pub fn set_fail(&self, msg: Option<&str>) {
        *self.fail.lock().expect("lock") = msg.map(str::to_string);
    }
    pub fn n(&self) -> usize {
        self.calls.lock().expect("lock").len()
    }
    pub fn texts(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("lock")
            .iter()
            .map(|c| c.0.clone())
            .collect()
    }
    pub fn langs(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("lock")
            .iter()
            .map(|c| c.1.clone())
            .collect()
    }
}

#[async_trait]
impl Tts for FakeTts {
    async fn synthesize(
        &self,
        req: &SpeechRequest,
        _us: &UserSettings,
    ) -> Result<Vec<u8>, TtsError> {
        let n = {
            let mut calls = self.calls.lock().expect("lock");
            calls.push((
                req.text.clone(),
                req.language.clone(),
                req.voice.clone(),
                req.instruction.clone(),
            ));
            calls.len()
        };
        if let Some(f) = self.fail.lock().expect("lock").clone() {
            return Err(TtsError(f));
        }
        let mut out = MP3.to_vec();
        out.extend(n.to_string().as_bytes());
        Ok(out)
    }
    async fn health(&self, _us: &UserSettings) -> (bool, String) {
        (true, "ok".into())
    }
}

// ---------------------------------------------------------------- Event (threading.Event)

#[derive(Clone)]
pub struct Event(Arc<watch::Sender<bool>>);

impl Default for Event {
    fn default() -> Self {
        Self(Arc::new(watch::channel(false).0))
    }
}

impl Event {
    pub fn set(&self) {
        self.0.send_replace(true);
    }
    pub fn clear(&self) {
        self.0.send_replace(false);
    }
    pub async fn wait(&self, secs: u64) -> bool {
        let mut rx = self.0.subscribe();
        tokio::time::timeout(Duration::from_secs(secs), rx.wait_for(|v| *v))
            .await
            .is_ok_and(|r| r.is_ok())
    }
}

// ---------------------------------------------------------------- FakeAnki (+ AudioAnki, LookupAnki, EditorOpenAnki)

/// One fake covering `FakeAnki`, `AudioAnki`/`NoteAnki` (every call recorded; media and field updates
/// return null), `LookupAnki` (`notes` = searchable collection) and `EditorOpenAnki` (`open_editor`).
pub struct FakeAnki {
    pub fields: Vec<String>,
    pub decks: Vec<String>,
    pub added: Mutex<Vec<Value>>,
    pub calls: Mutex<Vec<(String, Value)>>,
    pub notes: Mutex<Option<BTreeMap<i64, String>>>,
    pub open_editor: Mutex<bool>,
}

impl FakeAnki {
    pub fn new() -> Arc<Self> {
        Self::with(None, None)
    }

    pub fn with(fields: Option<&[&str]>, decks: Option<&[&str]>) -> Arc<Self> {
        let f = fields.unwrap_or(&["Text", "Expression", "Translation", "HINT", "NOTE", "Audio"]);
        let d = decks.unwrap_or(&["Polish", "French", "English"]);
        Arc::new(Self {
            fields: f.iter().map(|x| x.to_string()).collect(),
            decks: d.iter().map(|x| x.to_string()).collect(),
            added: Mutex::new(vec![]),
            calls: Mutex::new(vec![]),
            notes: Mutex::new(None),
            open_editor: Mutex::new(false),
        })
    }

    pub fn lookup(notes: &[(i64, &str)]) -> Arc<Self> {
        let a = Self::new();
        a.set_notes(notes);
        a
    }

    pub fn set_notes(&self, notes: &[(i64, &str)]) {
        *self.notes.lock().expect("lock") =
            Some(notes.iter().map(|(k, v)| (*k, v.to_string())).collect());
    }

    pub fn names(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("lock")
            .iter()
            .map(|c| c.0.clone())
            .collect()
    }

    pub fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().expect("lock").clone()
    }

    pub fn clear(&self) {
        self.calls.lock().expect("lock").clear();
    }

    pub fn added(&self) -> Vec<Value> {
        self.added.lock().expect("lock").clone()
    }

    fn handle(&self, req: &HttpRequest) -> Value {
        let b = req.json();
        let a = b["action"].as_str().unwrap_or("").to_string();
        let p = b["params"].clone();
        self.calls
            .lock()
            .expect("lock")
            .push((a.clone(), p.clone()));
        let ok = |v: Value| json!({"result": v, "error": null});
        if a == "updateNoteFields" && *self.open_editor.lock().expect("lock") {
            return json!({"result": null,
                          "error": "Close the affected editor before this API write, even if its content is saved."});
        }
        if let Some(notes) = self.notes.lock().expect("lock").as_ref() {
            if a == "findNotes" {
                return ok(json!(notes.keys().collect::<Vec<_>>()));
            }
            if a == "notesInfo" {
                let res: Vec<Value> = p["notes"]
                    .as_array()
                    .map(|ids| {
                        ids.iter()
                            .filter_map(Value::as_i64)
                            .map(|i| json!({"noteId": i, "fields": {"Text": {"value": notes.get(&i).cloned().unwrap_or_default()}}}))
                            .collect()
                    })
                    .unwrap_or_default();
                return ok(Value::Array(res));
            }
        }
        match a.as_str() {
            "version" => ok(json!(6)),
            "modelNames" => ok(json!(["Cloze"])),
            "modelFieldNames" => ok(json!(self.fields)),
            "deckNames" => ok(json!(self.decks)),
            "addNote" => {
                self.added.lock().expect("lock").push(p["note"].clone());
                ok(json!(123))
            }
            _ => ok(Value::Null),
        }
    }

    pub fn transport(self: &Arc<Self>) -> SharedTransport {
        let me = self.clone();
        MockTransport::shared(move |req| Ok(HttpResponse::json(200, &me.handle(req))))
    }

    pub fn client(self: &Arc<Self>, s: &Arc<Settings>) -> AnkiConnect {
        AnkiConnect::new(s.clone(), self.transport())
    }
}

pub fn anki_down(s: &Arc<Settings>) -> AnkiConnect {
    AnkiConnect::new(
        s.clone(),
        MockTransport::shared(|_| Ok(HttpResponse::new(500))),
    )
}

/// `httpx.MockTransport` over a list of canned replies, recording request bodies.
pub fn scripted(replies: Vec<Reply>) -> (SharedTransport, Arc<Mutex<Vec<HttpRequest>>>) {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let queue = Arc::new(Mutex::new(std::collections::VecDeque::from(replies)));
    let s2 = sent.clone();
    let t = MockTransport::shared(move |req| {
        s2.lock().expect("lock").push(req.clone());
        match queue.lock().expect("lock").pop_front() {
            Some(Reply::Status(code)) => Ok(HttpResponse::new(code)),
            Some(Reply::Content(v)) => Ok(HttpResponse::json(
                200,
                &json!({"choices": [{"message": {"content": serde_json::to_string(&v).unwrap_or_default()}}]}),
            )),
            Some(Reply::Raw(r)) => Ok(r),
            Some(Reply::NetErr) => Err(TransportError("boom".into())),
            None => Err(TransportError("no more replies".into())),
        }
    });
    (t, sent)
}

pub enum Reply {
    Status(u16),
    /// A chat completion whose message content is this JSON.
    Content(Value),
    Raw(HttpResponse),
    NetErr,
}

pub fn bodies(sent: &Arc<Mutex<Vec<HttpRequest>>>) -> Vec<Value> {
    sent.lock()
        .expect("lock")
        .iter()
        .map(HttpRequest::json)
        .collect()
}
