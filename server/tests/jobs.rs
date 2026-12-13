//! Port of `backend/tests/test_jobs.py`.
mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Map, Value, json};
use tower::ServiceExt;

use anki_cloze::api::{AppState, router};
use anki_cloze::config::Settings;
use anki_cloze::generator::{GenerationError, GenerationRequest, Generator};
use anki_cloze::jobs::{JobFuture, JobRegistry};
use anki_cloze::models::{Details, GeneratedCard};
use anki_cloze::service::{Hooks, Service};
use anki_cloze::tts::{SpeechRequest, Tts, TtsError};
use anki_cloze::user_settings::UserSettings;
use common::*;

const WAIT: Duration = Duration::from_secs(10);

/// Generator that signals when a call starts and waits on an event so tests can trigger cancel deterministically.
#[derive(Default)]
struct BlockingGen {
    calls: Mutex<Vec<String>>,
    entered: Event,
    release: Event,
}

#[async_trait]
impl Generator for BlockingGen {
    fn model(&self, _us: &UserSettings) -> String {
        "blocking".into()
    }
    fn prompt_version(&self, _us: &UserSettings) -> String {
        "abcd1234".into()
    }
    async fn generate(
        &self,
        req: &GenerationRequest,
        _us: &UserSettings,
    ) -> Result<GeneratedCard, GenerationError> {
        let n = {
            let mut c = self.calls.lock().unwrap();
            c.push(req.text.clone());
            c.len()
        };
        self.entered.set();
        self.release.wait(5).await;
        let form = format!("form{n}");
        let lang = req
            .language_hint
            .clone()
            .or_else(|| req.force_language.clone())
            .unwrap_or_else(|| "fr".into());
        Ok(serde_json::from_value(json!({
            "language": lang, "language_confidence": "high", "language_reason": "r",
            "expression": req.text, "form_used": form, "is_base_form": false,
            "grammar": {"gender": null, "article": null, "aspect_pair": null},
            "text": format!("Il {{{{c1::{form}}}}}."), "translation": "Он <b>сделал</b>.", "hint": "",
            "meaning_gloss_ru": "знач",
        }))
        .unwrap())
    }
    async fn generate_details(
        &self,
        _card: &Map<String, Value>,
        _us: &UserSettings,
    ) -> Result<Option<Details>, GenerationError> {
        self.entered.set();
        self.release.wait(5).await;
        Ok(Some(
            serde_json::from_value(
                json!({"contractions": [{"form": "qu'il", "parts": "que + il"}],
                                          "words": [], "construction": null, "etymology": null}),
            )
            .unwrap(),
        ))
    }
    async fn health(&self) -> (bool, String) {
        (true, "ok".into())
    }
}

#[derive(Default)]
struct BlockingTts {
    calls: Mutex<Vec<String>>,
    entered: Event,
    release: Event,
}

#[async_trait]
impl Tts for BlockingTts {
    async fn synthesize(
        &self,
        req: &SpeechRequest,
        _us: &UserSettings,
    ) -> Result<Vec<u8>, TtsError> {
        let n = {
            let mut c = self.calls.lock().unwrap();
            c.push(req.text.clone());
            c.len()
        };
        self.entered.set();
        self.release.wait(5).await;
        let mut out = MP3.to_vec();
        out.extend(n.to_string().as_bytes());
        Ok(out)
    }
    async fn health(&self, _us: &UserSettings) -> (bool, String) {
        (true, "ok".into())
    }
}

fn jsettings(tmp: &std::path::Path) -> Settings {
    let mut s = tts_settings(tmp, "j.db", "test/model");
    details_on(&mut s, &[("fr", true)]);
    s
}

async fn make(
    tmp: &std::path::Path,
    notes: Vec<anki_cloze::models::SourceNoteIn>,
    bg: Arc<BlockingGen>,
    tts: Option<Arc<BlockingTts>>,
    anki: Option<Arc<FakeAnki>>,
) -> Arc<Service> {
    let s = Arc::new(jsettings(tmp));
    let st = store(&s).await;
    let anki = anki.map(|a| a.client(&s));
    Arc::new(Service::new(
        s,
        st,
        sources(notes),
        bg,
        anki,
        tts.map(|t| t as Arc<dyn Tts>),
    ))
}

fn fr(n: usize) -> Vec<anki_cloze::models::SourceNoteIn> {
    (1..=n)
        .map(|i| note(&format!("S:{i}"), &format!("mot{i}"), Some("fr")))
        .collect()
}

fn job<F, Fut>(svc: &Arc<Service>, f: F) -> impl FnOnce(Hooks) -> JobFuture
where
    F: FnOnce(Arc<Service>, Hooks) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = anki_cloze::error::Result<Value>> + Send + 'static,
{
    let svc = svc.clone();
    move |h| Box::pin(f(svc, h))
}

fn jid(j: &Value) -> String {
    j["id"].as_str().unwrap().to_string()
}

// ---------- Sync cancel: keeps in-flight item, stops before next ----------

#[tokio::test]
async fn test_sync_cancel_keeps_inflight_and_leaves_rest_pending() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    let svc = make(tmp.path(), fr(3), bg.clone(), None, None).await;
    let reg = JobRegistry::new();
    let j = reg
        .start(
            "sync",
            None,
            None,
            "Starting",
            job(&svc, |s, h| async move { s.sync(&h, None).await }),
        )
        .unwrap();
    assert!(bg.entered.wait(3).await);
    reg.cancel(&jid(&j)).unwrap();
    bg.release.set();

    let done = reg.wait(&jid(&j), WAIT).await.unwrap();
    assert_eq!(done["status"], json!("cancelled"));
    assert_eq!(done["result"]["cancelled"], json!(true));
    assert_eq!(done["result"]["generated"], json!(1));
    assert_eq!(done["result"]["remaining_pending"], json!(2));
    assert_eq!(
        svc.store
            .list_cards(Some("generated"), None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(svc.store.pending_notes(10).await.unwrap().len(), 2);
}

// ---------- Approve cancel: keeps already-approved, leaves rest unapproved ----------

#[tokio::test]
async fn test_approve_cancel_keeps_approved_and_stops_at_next() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    bg.release.set();
    let tts = Arc::new(BlockingTts::default());
    let svc = make(tmp.path(), fr(2), bg, Some(tts.clone()), None).await;
    svc.sync(&none(), None).await.unwrap();
    let cs = svc.store.list_cards(Some("generated"), None).await.unwrap();
    let (c1, c2) = (id(&cs[0]), id(&cs[1]));

    let reg = JobRegistry::new();
    let j = reg
        .start(
            "approve",
            None,
            None,
            "Starting",
            job(&svc, move |s, h| async move {
                s.approve(&[c1, c2], &h, None).await
            }),
        )
        .unwrap();
    assert!(tts.entered.wait(3).await);
    reg.cancel(&jid(&j)).unwrap();
    tts.release.set();

    let done = reg.wait(&jid(&j), WAIT).await.unwrap();
    assert_eq!(done["status"], json!("cancelled"));
    assert_eq!(done["result"]["cancelled"], json!(true));
    assert_eq!(done["result"]["approved"], json!([c1]));
    assert_eq!(
        svc.store.get_card(c1).await.unwrap().unwrap()["status"],
        json!("approved")
    );
    assert_eq!(
        svc.store.get_card(c2).await.unwrap().unwrap()["status"],
        json!("generated")
    );
}

// ---------- Single-card cancel: discards result, leaves card unchanged ----------

#[tokio::test]
async fn test_single_card_regenerate_cancel_discards_result() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    bg.release.set();
    let svc = make(tmp.path(), fr(1), bg.clone(), None, None).await;
    svc.sync(&none(), None).await.unwrap();
    let before = svc.store.list_cards(None, None).await.unwrap().remove(0);
    let cid = id(&before);

    bg.entered.clear();
    bg.release.clear();
    let reg = JobRegistry::new();
    let j = reg
        .start(
            "regenerate",
            Some(cid),
            None,
            "Starting",
            job(&svc, move |s, h| async move {
                Ok(json!(s.regenerate(cid, None, None, &h, None).await?))
            }),
        )
        .unwrap();
    assert!(bg.entered.wait(3).await);
    reg.cancel(&jid(&j)).unwrap();
    bg.release.set();

    let done = reg.wait(&jid(&j), WAIT).await.unwrap();
    assert_eq!(done["status"], json!("cancelled"));
    assert_eq!(done["result"], Value::Null);
    let after = svc.store.get_card(cid).await.unwrap().unwrap();
    assert_eq!(after["text"], before["text"]);
    assert_eq!(after["form_used"], before["form_used"]);
}

#[tokio::test]
async fn test_single_card_audio_cancel_discards_without_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    bg.release.set();
    let tts = Arc::new(BlockingTts::default());
    tts.release.set();
    let svc = make(tmp.path(), fr(1), bg, Some(tts.clone()), None).await;
    svc.sync(&none(), None).await.unwrap();
    let cid = id(&svc.store.list_cards(None, None).await.unwrap()[0]);
    svc.approve(&[cid], &none(), None).await.unwrap();
    let before = svc.store.get_card(cid).await.unwrap().unwrap();
    let path = svc.audio_path(s(&before, "audio_file"));
    let before_bytes = std::fs::read(&path).unwrap();

    tts.entered.clear();
    tts.release.clear();
    let reg = JobRegistry::new();
    let j = reg
        .start(
            "regenerate_audio",
            Some(cid),
            None,
            "Starting",
            job(&svc, move |s, h| async move {
                Ok(json!(
                    s.regenerate_audio(cid, &h, None).await?.map(|r| r.card)
                ))
            }),
        )
        .unwrap();
    assert!(tts.entered.wait(3).await);
    reg.cancel(&jid(&j)).unwrap();
    tts.release.set();

    let done = reg.wait(&jid(&j), WAIT).await.unwrap();
    assert_eq!(done["status"], json!("cancelled"));
    assert_eq!(done["result"], Value::Null);
    assert_eq!(std::fs::read(&path).unwrap(), before_bytes);
}

#[tokio::test]
async fn test_single_card_add_child_cancel_does_not_insert() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    bg.release.set();
    let svc = make(tmp.path(), fr(1), bg.clone(), None, None).await;
    svc.sync(&none(), None).await.unwrap();
    let cid = id(&svc.store.list_cards(None, None).await.unwrap()[0]);

    bg.entered.clear();
    bg.release.clear();
    let reg = JobRegistry::new();
    let j = reg
        .start(
            "new_form",
            Some(cid),
            None,
            "Starting",
            job(&svc, move |s, h| async move {
                Ok(json!(s.add_child(cid, "new_form", &h, None).await?))
            }),
        )
        .unwrap();
    assert!(bg.entered.wait(3).await);
    reg.cancel(&jid(&j)).unwrap();
    bg.release.set();

    let done = reg.wait(&jid(&j), WAIT).await.unwrap();
    assert_eq!(done["status"], json!("cancelled"));
    assert_eq!(svc.store.list_cards(None, None).await.unwrap().len(), 1);
}

// ---------- Concurrency & non-cancellable push/export ----------

#[tokio::test]
async fn test_concurrency_rules_and_non_cancellable_push() {
    let reg = JobRegistry::new();
    let gate = Event::default();
    let started = Event::default();
    let hold = |gate: &Event, started: &Event| {
        let (g, st) = (gate.clone(), started.clone());
        move |_h: Hooks| -> JobFuture {
            Box::pin(async move {
                st.set();
                g.wait(5).await;
                Ok(json!({"ok": true}))
            })
        }
    };

    let j1 = reg
        .start("sync", None, None, "Starting", hold(&gate, &started))
        .unwrap();
    assert!(started.wait(3).await);

    // Sync conflicts with Sync, Approve, Push, Export
    for kind in ["sync", "approve", "push", "export"] {
        let e = reg
            .start(kind, None, None, "Starting", hold(&gate, &started))
            .unwrap_err();
        assert!(
            matches!(e, anki_cloze::error::Error::Conflict(_)),
            "{kind}: {e}"
        );
    }

    // Card jobs on different cards can run in parallel, but not two on the same card
    let c1 = reg
        .start(
            "regenerate",
            Some(1),
            None,
            "Starting",
            hold(&gate, &started),
        )
        .unwrap();
    let c2 = reg
        .start(
            "regenerate",
            Some(2),
            None,
            "Starting",
            hold(&gate, &started),
        )
        .unwrap();
    let e = reg
        .start(
            "regenerate_audio",
            Some(1),
            None,
            "Starting",
            hold(&gate, &started),
        )
        .unwrap_err();
    assert!(matches!(e, anki_cloze::error::Error::Conflict(_)));

    assert_eq!(reg.list_active().len(), 3);
    gate.set();
    for j in [&j1, &c1, &c2] {
        assert_eq!(
            reg.wait(&jid(j), WAIT).await.unwrap()["status"],
            json!("done")
        );
    }

    // Push is not cancellable
    gate.clear();
    started.clear();
    let jp = reg
        .start("push", None, None, "Starting", hold(&gate, &started))
        .unwrap();
    assert!(started.wait(3).await);
    let e = reg.cancel(&jid(&jp)).unwrap_err();
    assert!(e.to_string().contains("cannot be cancelled"));
    gate.set();
    assert_eq!(
        reg.wait(&jid(&jp), WAIT).await.unwrap()["status"],
        json!("done")
    );
}

// ---------- API integration: 202, 409, active jobs, settings endpoints ----------

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value, Vec<u8>) {
    let mut b = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json, bytes)
}

#[tokio::test]
async fn test_api_jobs_and_settings_endpoints() {
    let tmp = tempfile::tempdir().unwrap();
    let bg = Arc::new(BlockingGen::default());
    bg.release.set();
    let tts = Arc::new(BlockingTts::default());
    tts.release.set();
    let svc = make(
        tmp.path(),
        fr(1),
        bg.clone(),
        Some(tts),
        Some(FakeAnki::new()),
    )
    .await;
    let test_jobs = JobRegistry::new();
    let app = router(AppState {
        svc,
        jobs: test_jobs.clone(),
    });

    // Settings GET / PATCH / DELETE
    let (st, b, _) = call(&app, "GET", "/api/settings", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["values"]["languages.fr.deck"], json!("French"));
    let (st, b, _) = call(
        &app,
        "PATCH",
        "/api/settings",
        Some(json!({"languages.fr.details": false})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["values"]["languages.fr.details"], json!(false));
    let (st, b, _) = call(&app, "DELETE", "/api/settings/languages.fr.details", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["values"]["languages.fr.details"], json!(true));

    // Anki decks endpoint
    let (st, b, _) = call(&app, "GET", "/api/anki/decks", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["available"], json!(true));
    assert!(b["decks"].as_array().unwrap().contains(&json!("French")));

    // Sync returns 202 + job_id, conflict returns 409, active jobs lists running job
    bg.entered.clear();
    bg.release.clear();
    let (st, b, _) = call(&app, "POST", "/api/sync", None).await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let jid = b["job_id"].as_str().unwrap().to_string();
    assert!(bg.entered.wait(3).await);

    assert_eq!(
        call(&app, "POST", "/api/sync", None).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/cards/approve",
            Some(json!({"ids": [1]}))
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (_, active, _) = call(&app, "GET", "/api/jobs?active=true", None).await;
    assert!(
        active
            .as_array()
            .unwrap()
            .iter()
            .any(|j| j["id"] == json!(jid))
    );

    bg.release.set();
    let done = test_jobs.wait(&jid, WAIT).await.unwrap();
    assert_eq!(done["status"], json!("done"));
    assert_eq!(done["result"]["generated"], json!(1));

    // TTS sample job
    let (st, b, _) = call(
        &app,
        "POST",
        "/api/tts/sample",
        Some(json!({"language": "fr", "voice": "Kore", "instruction": "Slowly"})),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let sj = test_jobs
        .wait(b["job_id"].as_str().unwrap(), WAIT)
        .await
        .unwrap();
    assert_eq!(sj["status"], json!("done"));
    let url = sj["result"]["url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/api/tts/samples/"));
    let (st, _, bytes) = call(&app, "GET", &url, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(bytes.starts_with(MP3));
}
