//! One HTTP-level test per route: status code and body shape, plus the 404 / 409 / 422 cases.
mod common;

use std::sync::Arc;
use std::time::Duration;

use anki_cloze::api::{AppState, router};
use anki_cloze::jobs::JobRegistry;
use anki_cloze::service::Service;
use anki_cloze::tts::Tts;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Ctx {
    app: Router,
    svc: Arc<Service>,
    tts: Arc<FakeTts>,
    fr: i64,
    pl: i64,
    _tmp: tempfile::TempDir,
}

async fn ctx_with(anki: Option<Arc<FakeAnki>>) -> Ctx {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = tts_settings(tmp.path(), "t.db", "test/model");
    details_on(&mut s, &[("fr", true), ("pl", false)]);
    let s = Arc::new(s);
    let st = store(&s).await;
    let tts = FakeTts::new();
    let notes = vec![note("S:f", "f", Some("fr")), note("S:p", "p", Some("pl"))];
    let anki = anki.map(|a| a.client(&s));
    let svc = Arc::new(Service::new(
        s,
        st,
        sources(notes),
        FakeGen::det(details_fixture()),
        anki,
        Some(tts.clone() as Arc<dyn Tts>),
    ));
    svc.sync(&none(), None).await.unwrap();
    let cs = svc.store.list_cards(None, None).await.unwrap();
    let by = |l: &str| id(cs.iter().find(|c| common::s(c, "language") == l).unwrap());
    let (fr, pl) = (by("fr"), by("pl"));
    let app = router(AppState {
        svc: svc.clone(),
        jobs: JobRegistry::new(),
    });
    Ctx {
        app,
        svc,
        tts,
        fr,
        pl,
        _tmp: tmp,
    }
}

async fn ctx() -> Ctx {
    ctx_with(Some(FakeAnki::new())).await
}

async fn call_raw(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, Value, Vec<u8>, String) {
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
    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json, bytes, ctype)
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let b = body.map(|v| v.to_string());
    let (st, j, _, _) = call_raw(app, method, uri, b.as_deref()).await;
    (st, j)
}

/// Poll `GET /api/jobs/{id}` until the job leaves `running`.
async fn wait(app: &Router, job: &Value) -> Value {
    let jid = job["job_id"].as_str().expect("job_id");
    for _ in 0..500 {
        let (st, j) = call(app, "GET", &format!("/api/jobs/{jid}"), None).await;
        assert_eq!(st, StatusCode::OK);
        if j["status"] != json!("running") {
            return j;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("job {jid} did not finish");
}

async fn start_and_wait(app: &Router, method: &str, uri: &str, body: Option<Value>) -> Value {
    let (st, b) = call(app, method, uri, body).await;
    assert_eq!(st, StatusCode::ACCEPTED, "{uri}: {b}");
    assert_eq!(b.as_object().unwrap().len(), 1, "{b}");
    wait(app, &b).await
}

fn detail(b: &Value) -> &str {
    b["detail"]
        .as_str()
        .unwrap_or_else(|| panic!("no string detail in {b}"))
}

/// FastAPI 422 body: `{"detail": [{"type", "loc", "msg", "input"}, ...]}`.
fn assert_422(st: StatusCode, b: &Value, ty: &str, loc: Value) {
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{b}");
    let d = b["detail"]
        .as_array()
        .unwrap_or_else(|| panic!("422 detail not a list: {b}"));
    assert!(
        d.iter().any(|e| e["type"] == json!(ty) && e["loc"] == loc),
        "{ty} at {loc} not in {b}"
    );
    for e in d {
        for k in ["type", "loc", "msg", "input"] {
            assert!(e.get(k).is_some(), "{k} missing in {e}");
        }
    }
}

const CARD_KEYS: [&str; 6] = [
    "validation_errors",
    "details_enabled",
    "details_stale",
    "audio_enabled",
    "audio_url",
    "flagged",
];

fn assert_card_shape(c: &Value) {
    let m = c
        .as_object()
        .unwrap_or_else(|| panic!("card is not an object: {c}"));
    for k in CARD_KEYS {
        assert!(m.contains_key(k), "{k} missing");
    }
    for k in [
        "id",
        "source_note_id",
        "language",
        "text",
        "status",
        "audio_file",
        "details",
        "error",
        "anki_note_id",
    ] {
        assert!(
            m.contains_key(k),
            "column {k} missing (null must be serialized)"
        );
    }
    assert!(c["details_stale"].is_boolean() && c["flagged"].is_boolean());
    assert!(c["audio_enabled"].is_boolean() && c["details_enabled"].is_boolean());
    assert!(c["validation_errors"].is_array());
}

// ---------- status / settings / anki / tts ----------

#[tokio::test]
async fn route_get_status() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/status", None).await;
    assert_eq!(st, StatusCode::OK);
    for k in ["checks", "sync", "push"] {
        assert!(b.get(k).is_some(), "{k} missing in {b}");
    }
    let ch = &b["checks"]["openrouter"];
    for k in ["label", "ok", "message", "action"] {
        assert!(ch.get(k).is_some(), "{k} missing in {ch}");
    }
    assert_eq!(b["sync"]["enabled"], json!(true));
}

#[tokio::test]
async fn route_get_patch_settings() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/settings", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b["values"].is_object());
    assert_eq!(b["values"]["languages.fr.audio"], json!(true));
    let (st, b) = call(
        &c.app,
        "PATCH",
        "/api/settings",
        Some(json!({"languages.pl.deck": "Polski"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["values"]["languages.pl.deck"], json!("Polski"));
    // bad key / bad value / empty payload -> 400 with string detail
    let (st, b) = call(&c.app, "PATCH", "/api/settings", Some(json!({"nope": 1}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(!detail(&b).is_empty());
    let (st, b) = call(
        &c.app,
        "PATCH",
        "/api/settings",
        Some(json!({"languages.fr.audio": "yes"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{b}");
    let (st, _) = call(&c.app, "PATCH", "/api/settings", Some(json!({}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // missing body / invalid JSON -> 422
    let (st, b) = call(&c.app, "PATCH", "/api/settings", None).await;
    assert_422(st, &b, "missing", json!(["body"]));
    let (st, b, _, _) = call_raw(&c.app, "PATCH", "/api/settings", Some("{oops")).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(b["detail"][0]["type"], json!("json_invalid"));
}

#[tokio::test]
async fn route_delete_setting() {
    let c = ctx().await;
    call(
        &c.app,
        "PATCH",
        "/api/settings",
        Some(json!({"prompts.card": "custom"})),
    )
    .await;
    // key contains a dot (and the route accepts slashes)
    let (st, b) = call(&c.app, "DELETE", "/api/settings/prompts.card", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_ne!(b["values"]["prompts.card"], json!("custom"));
    let (st, b) = call(&c.app, "DELETE", "/api/settings/no/such.key", None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(!detail(&b).is_empty());
}

#[tokio::test]
async fn route_get_anki_decks() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/anki/decks", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["available"], json!(true));
    assert!(b["decks"].is_array() && b["reason"].is_null());
    let c = ctx_with(None).await;
    let (st, b) = call(&c.app, "GET", "/api/anki/decks", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        b,
        json!({"available": false, "decks": [], "reason": "AnkiConnect not configured"})
    );
}

#[tokio::test]
async fn route_get_tts_voices() {
    let c = ctx().await;
    // FakeTts has no voices_for_model -> "not configured" shape
    let (st, b) = call(&c.app, "GET", "/api/tts/voices?model=x/y", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        b,
        json!({"available": false, "model": "x/y", "voices": [], "reason": "TTS client not configured"})
    );
    let (st, b) = call(&c.app, "GET", "/api/tts/voices", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["model"], json!(""));
}

#[tokio::test]
async fn route_post_tts_sample_and_get_sample_file() {
    let c = ctx().await;
    let j = start_and_wait(
        &c.app,
        "POST",
        "/api/tts/sample",
        Some(json!({"language": "fr"})),
    )
    .await;
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_eq!(j["kind"], json!("tts_sample"));
    let url = j["result"]["url"]
        .as_str()
        .unwrap_or_else(|| panic!("no url in {j}"))
        .to_string();
    assert!(url.starts_with("/api/tts/samples/"));
    let (st, _, bytes, ctype) = call_raw(&c.app, "GET", &url, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ctype, "audio/mpeg");
    assert!(bytes.starts_with(b"ID3"));
    assert_eq!(c.tts.n(), 1); // only the sample was synthesized
}

#[tokio::test]
async fn route_post_tts_sample_errors() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "POST", "/api/tts/sample", Some(json!({}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(detail(&b), "language is required");
    let (st, b) = call(
        &c.app,
        "POST",
        "/api/tts/sample",
        Some(json!({"language": "pl"})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        detail(&b),
        "TTS model and voice must be configured for 'pl'"
    );
    let (st, b) = call(&c.app, "POST", "/api/tts/sample", None).await;
    assert_422(st, &b, "missing", json!(["body"]));
    let (st, b) = call(&c.app, "GET", "/api/tts/samples/nope.mp3", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "sample not found");
}

// ---------- jobs ----------

#[tokio::test]
async fn route_jobs_list_get_cancel() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/jobs", None).await;
    assert_eq!((st, b), (StatusCode::OK, json!([])));
    let (st, b) = call(&c.app, "GET", "/api/jobs?active=false", None).await;
    assert_eq!((st, b), (StatusCode::OK, json!([])));
    let (st, b) = call(&c.app, "GET", "/api/jobs?active=maybe", None).await;
    assert_422(st, &b, "bool_parsing", json!(["query", "active"]));
    let (st, b) = call(&c.app, "GET", "/api/jobs/nope", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "job not found");
    let (st, b) = call(&c.app, "POST", "/api/jobs/nope/cancel", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "job not found");

    let j = start_and_wait(
        &c.app,
        "POST",
        "/api/cards/approve",
        Some(json!({"ids": [c.fr]})),
    )
    .await;
    let keys: Vec<&str> = j.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec![
            "id",
            "kind",
            "card_id",
            "status",
            "cancellable",
            "cancel_requested",
            "phase",
            "done",
            "total",
            "current_item",
            "result",
            "error",
            "started_at"
        ]
    );
    // cancelling a finished job returns it unchanged
    let jid = j["id"].as_str().unwrap();
    let (st, b) = call(&c.app, "POST", &format!("/api/jobs/{jid}/cancel"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b["status"], json!("done"));
    assert_eq!(b["cancel_requested"], json!(false));
}

// ---------- sync / cards / notes ----------

#[tokio::test]
async fn route_post_sync() {
    let c = ctx().await;
    let j = start_and_wait(&c.app, "POST", "/api/sync", None).await;
    assert_eq!(j["kind"], json!("sync"));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert!(j["result"].is_object());
}

#[tokio::test]
async fn route_get_cards_and_filters() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/cards", None).await;
    assert_eq!(st, StatusCode::OK);
    let all = b.as_array().unwrap();
    assert_eq!(all.len(), 2);
    all.iter().for_each(assert_card_shape);
    let fr = all.iter().find(|x| x["id"] == json!(c.fr)).unwrap();
    assert_eq!(fr["details_enabled"], json!(true));
    assert_eq!(fr["audio_enabled"], json!(true));
    assert_eq!(fr["audio_url"], Value::Null);
    let (_, b) = call(&c.app, "GET", "/api/cards?language=pl", None).await;
    assert_eq!(b.as_array().unwrap().len(), 1);
    assert_eq!(b[0]["details_enabled"], json!(false));
    let (_, b) = call(&c.app, "GET", "/api/cards?status=approved", None).await;
    assert_eq!(b, json!([]));
    let (_, b) = call(&c.app, "GET", "/api/cards?flagged=true", None).await;
    assert!(
        b.as_array()
            .unwrap()
            .iter()
            .all(|x| x["flagged"] == json!(true))
    );
    let (st, b) = call(&c.app, "GET", "/api/cards?flagged=perhaps", None).await;
    assert_422(st, &b, "bool_parsing", json!(["query", "flagged"]));
}

#[tokio::test]
async fn route_get_unsupported_notes() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", "/api/notes/unsupported", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.is_array());
}

#[tokio::test]
async fn route_patch_card() {
    let c = ctx().await;
    let (st, b) = call(
        &c.app,
        "PATCH",
        &format!("/api/cards/{}", c.fr),
        Some(json!({"translation": "Он <b>прыгнул</b>."})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_card_shape(&b);
    assert_eq!(b["translation"], json!("Он <b>прыгнул</b>."));
    let (st, b) = call(
        &c.app,
        "PATCH",
        "/api/cards/9999",
        Some(json!({"hint": ""})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "card not found");
    let (st, b) = call(&c.app, "PATCH", "/api/cards/abc", Some(json!({"hint": ""}))).await;
    assert_422(st, &b, "int_parsing", json!(["path", "card_id"]));
    let (st, b) = call(&c.app, "PATCH", &format!("/api/cards/{}", c.fr), None).await;
    assert_422(st, &b, "missing", json!(["body"]));
}

#[tokio::test]
async fn route_post_approve() {
    let c = ctx().await;
    let j = start_and_wait(
        &c.app,
        "POST",
        "/api/cards/approve",
        Some(json!({"ids": [c.fr, c.pl]})),
    )
    .await;
    assert_eq!(j["kind"], json!("approve"));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_eq!(j["result"]["approved"], json!([c.fr, c.pl]));
    let (st, b) = call(&c.app, "POST", "/api/cards/approve", Some(json!({}))).await;
    assert_422(st, &b, "missing", json!(["body", "ids"]));
    let (st, b) = call(
        &c.app,
        "POST",
        "/api/cards/approve",
        Some(json!({"ids": ["x"]})),
    )
    .await;
    assert_422(st, &b, "int_parsing", json!(["body", "ids", 0]));
}

#[tokio::test]
async fn route_post_reject_and_unreject() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "POST", &format!("/api/cards/{}/reject", c.fr), None).await;
    assert_eq!((st, b), (StatusCode::OK, json!({"ok": true})));
    assert_eq!(
        c.svc.store.get_card(c.fr).await.unwrap().unwrap()["status"],
        json!("rejected")
    );
    let (st, b) = call(
        &c.app,
        "POST",
        &format!("/api/cards/{}/unreject", c.fr),
        None,
    )
    .await;
    assert_eq!((st, b), (StatusCode::OK, json!({"ok": true})));
    assert_ne!(
        c.svc.store.get_card(c.fr).await.unwrap().unwrap()["status"],
        json!("rejected")
    );
    for action in ["reject", "unreject"] {
        let (st, b) = call(&c.app, "POST", &format!("/api/cards/9999/{action}"), None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert_eq!(detail(&b), "card not found");
    }
}

#[tokio::test]
async fn route_post_regenerate() {
    let c = ctx().await;
    let uri = format!("/api/cards/{}/regenerate", c.fr);
    let j = start_and_wait(
        &c.app,
        "POST",
        &uri,
        Some(json!({"instruction": "simpler"})),
    )
    .await;
    assert_eq!(j["kind"], json!("regenerate"));
    assert_eq!(j["card_id"], json!(c.fr));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_card_shape(&j["result"]);
    // body is optional
    let j = start_and_wait(&c.app, "POST", &uri, None).await;
    assert_eq!(j["status"], json!("done"), "{j}");
    let (st, _) = call(&c.app, "POST", "/api/cards/9999/regenerate", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_post_language() {
    let c = ctx().await;
    let uri = format!("/api/cards/{}/language", c.fr);
    let j = start_and_wait(&c.app, "POST", &uri, Some(json!({"language": "pl"}))).await;
    assert_eq!(j["kind"], json!("change_language"));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_eq!(j["result"]["language"], json!("pl"));
    assert_card_shape(&j["result"]);
    let (st, b) = call(&c.app, "POST", &uri, Some(json!({}))).await;
    assert_422(st, &b, "missing", json!(["body", "language"]));
    let (st, _) = call(
        &c.app,
        "POST",
        "/api/cards/9999/language",
        Some(json!({"language": "pl"})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_post_another_meaning_and_new_form() {
    let c = ctx().await;
    for (path, kind) in [
        ("another-meaning", "another_meaning"),
        ("new-form", "new_form"),
    ] {
        let j = start_and_wait(&c.app, "POST", &format!("/api/cards/{}/{path}", c.fr), None).await;
        assert_eq!(j["kind"], json!(kind));
        assert_eq!(j["status"], json!("done"), "{j}");
        assert_card_shape(&j["result"]);
        assert_ne!(j["result"]["id"], json!(c.fr));
        let (st, _) = call(&c.app, "POST", &format!("/api/cards/9999/{path}"), None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn route_get_card_audio() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "GET", &format!("/api/cards/{}/audio", c.fr), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "no audio");
    c.svc.approve(&[c.fr], &none(), None).await.unwrap();
    let (st, _, bytes, ctype) =
        call_raw(&c.app, "GET", &format!("/api/cards/{}/audio", c.fr), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ctype, "audio/mpeg");
    assert!(bytes.starts_with(b"ID3"));
    let (_, b) = call(&c.app, "GET", "/api/cards?language=fr", None).await;
    assert_eq!(
        b[0]["audio_url"],
        json!(format!("/api/cards/{}/audio", c.fr))
    );
    let (st, b) = call(&c.app, "GET", "/api/cards/9999/audio", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(detail(&b), "card not found");
}

#[tokio::test]
async fn route_post_regenerate_audio() {
    let c = ctx().await;
    let uri = format!("/api/cards/{}/regenerate-audio", c.fr);
    let (st, b) = call(&c.app, "POST", &uri, None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        detail(&b),
        "audio can only be regenerated for approved, failed, exported or sent cards"
    );
    c.svc.approve(&[c.fr, c.pl], &none(), None).await.unwrap();
    let j = start_and_wait(&c.app, "POST", &uri, None).await;
    assert_eq!(j["kind"], json!("regenerate_audio"));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_card_shape(&j["result"]);
    assert!(j["result"].as_object().unwrap().contains_key("anki"));
    let (st, b) = call(
        &c.app,
        "POST",
        &format!("/api/cards/{}/regenerate-audio", c.pl),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(detail(&b), "audio is not enabled for language 'pl'");
    let (st, _) = call(&c.app, "POST", "/api/cards/9999/regenerate-audio", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_post_regenerate_details() {
    let c = ctx().await;
    let j = start_and_wait(
        &c.app,
        "POST",
        &format!("/api/cards/{}/regenerate-details", c.fr),
        None,
    )
    .await;
    assert_eq!(j["kind"], json!("regenerate_details"));
    assert_eq!(j["status"], json!("done"), "{j}");
    assert_card_shape(&j["result"]);
    let r = j["result"].as_object().unwrap();
    assert!(r.contains_key("anki") && r.contains_key("details_error"));
    let (st, b) = call(
        &c.app,
        "POST",
        &format!("/api/cards/{}/regenerate-details", c.pl),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(detail(&b), "details are not enabled for language 'pl'");
    c.svc.reject(c.fr).await.unwrap();
    let (st, b) = call(
        &c.app,
        "POST",
        &format!("/api/cards/{}/regenerate-details", c.fr),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        detail(&b),
        "notes can only be regenerated for generated, approved, failed, exported or sent cards"
    );
    let (st, _) = call(&c.app, "POST", "/api/cards/9999/regenerate-details", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_post_resend_to_anki() {
    let c = ctx().await;
    let uri = format!("/api/cards/{}/resend-to-anki", c.fr);
    let (st, b) = call(&c.app, "POST", &uri, None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(detail(&b), "only sent or exported cards are in Anki");
    c.svc.approve(&[c.fr], &none(), None).await.unwrap();
    c.svc.push(&none(), None).await.unwrap();
    let (st, b) = call(&c.app, "POST", &uri, None).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_card_shape(&b);
    assert_eq!(b["anki"], json!({"updated": true, "audio": true}));
    let (st, _) = call(&c.app, "POST", "/api/cards/9999/resend-to-anki", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// ---------- push / export ----------

#[tokio::test]
async fn route_post_push() {
    let c = ctx().await;
    c.svc.approve(&[c.fr], &none(), None).await.unwrap();
    let j = start_and_wait(&c.app, "POST", "/api/push", None).await;
    assert_eq!(j["kind"], json!("push"));
    assert_eq!(j["cancellable"], json!(false));
    assert_eq!(j["result"], json!({"sent": 1, "failed": 0}));
    let c = ctx_with(None).await;
    let (st, b) = call(&c.app, "POST", "/api/push", None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(detail(&b), "AnkiConnect not configured");
    let c = ctx_with(Some(FakeAnki::with(
        Some(&["Text", "Expression", "Translation", "HINT", "NOTE"]),
        None,
    )))
    .await;
    let (st, b) = call(&c.app, "POST", "/api/push", None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(detail(&b).contains("add a field named Audio"));
}

#[tokio::test]
async fn route_post_export_and_confirm() {
    let c = ctx().await;
    let (st, b) = call(&c.app, "POST", "/api/export/confirm", None).await;
    assert_eq!((st, b), (StatusCode::OK, json!({"confirmed": 0})));
    let c2 = ctx_with(None).await;
    let (st, b) = call(&c2.app, "POST", "/api/export", None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(detail(&b), "templates need AnkiConnect once");
    // the job itself starts (202) and is not cancellable; with FakeAnki it fails reading templates or exports
    let (st, b) = call(&c.app, "POST", "/api/export", None).await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let j = wait(&c.app, &b).await;
    assert_eq!(j["kind"], json!("export"));
    assert_eq!(j["cancellable"], json!(false));
}

// ---------- conflicts / fallback ----------

#[tokio::test]
async fn route_conflict_409_and_unknown_path_404() {
    let c = ctx().await;
    // a running batch job blocks another batch kind
    let bg = c.svc.clone();
    let reg = JobRegistry::new();
    let app = router(AppState {
        svc: bg,
        jobs: reg.clone(),
    });
    let ev = Event::default();
    let ev2 = ev.clone();
    let f: anki_cloze::jobs::JobFuture = Box::pin(async move {
        ev2.wait(5).await;
        Ok(Value::Null)
    });
    reg.start("sync", None, None, "Fetching sources", move |_h| f)
        .unwrap();
    let (st, b) = call(
        &app,
        "POST",
        "/api/cards/approve",
        Some(json!({"ids": [c.fr]})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(detail(&b).contains("sync"), "{b}");
    let (_, b) = call(&app, "GET", "/api/jobs", None).await;
    assert_eq!(b.as_array().unwrap().len(), 1);
    ev.set();
    let (st, b) = call(&c.app, "GET", "/api/nope", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(b, json!({"detail": "Not Found"}));
}
