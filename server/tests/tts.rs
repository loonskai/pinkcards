//! Port of `backend/tests/test_tts.py`.
mod common;

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use anki_cloze::config::Settings;
use anki_cloze::http::HttpResponse;
use anki_cloze::service::Service;
use anki_cloze::sinks::apkg::{ApkgSink, deck_id, guid_for};
use anki_cloze::store::{MIGRATIONS, Row_, Store};
use anki_cloze::tts::base::{audio_filename, text_hash, tts_text};
use anki_cloze::tts::mp3::pcm_to_mp3;
use anki_cloze::tts::openrouter::OpenRouterTts;
use anki_cloze::tts::{SpeechRequest, Tts};
use anki_cloze::user_settings::UserSettings;
use base64::Engine;
use common::*;
use serde_json::{Map, Value, json};
use sha1::Digest;
use sqlx::{Connection, Executor};

const MP3: &[u8] = b"ID3\x04fake-mp3-bytes";

// ---------- helpers ----------

fn tsettings(tmp: &Path) -> Arc<Settings> {
    Arc::new(tts_settings(tmp, "t.db", "test/model"))
}

async fn make(
    tmp: &Path,
    tts: Option<Arc<FakeTts>>,
    anki: Option<Arc<FakeAnki>>,
) -> (Service, Arc<FakeTts>) {
    let s = tsettings(tmp);
    let st = store(&s).await;
    let tts = tts.unwrap_or_default();
    let notes = vec![note("S:a", "a", Some("fr")), note("S:b", "b", Some("pl"))];
    let anki = anki.map(|a| a.client(&s));
    let svc = Service::new(
        s,
        st,
        sources(notes),
        FakeGen::new(),
        anki,
        Some(tts.clone()),
    );
    svc.sync(&none(), None).await.unwrap();
    (svc, tts)
}

async fn cards(svc: &Service) -> std::collections::BTreeMap<String, Row_> {
    svc.store
        .list_cards(None, None)
        .await
        .unwrap()
        .into_iter()
        .map(|c| (s(&c, "language").to_string(), c))
        .collect()
}

async fn card(svc: &Service, id: i64) -> Row_ {
    svc.store.get_card(id).await.unwrap().unwrap()
}

async fn set(svc: &Service, k: &str, v: Value) {
    svc.update_settings(&json!({ k: v })).await.unwrap();
}

fn calls_of<'a>(calls: &'a [(String, Value)], name: &str) -> Vec<&'a Value> {
    calls
        .iter()
        .filter(|(a, _)| a == name)
        .map(|(_, p)| p)
        .collect()
}

// ---------- tts_text / names / config ----------

#[test]
fn test_tts_text() {
    for (src, out) in [
        (
            Some("Il ne {{c1::mange}} {{c1::jamais}} de pain."),
            "Il ne mange jamais de pain.",
        ),
        (Some("Il {{c1::mange::manger}} du pain"), "Il mange du pain"),
        (Some("{{c1::a::h1}} et {{c2::b::h2}}"), "a et b"),
        (
            Some("Il <b>mange</b>&nbsp;du&amp;pain<br>  ici {{c1::<i>là</i>}}"),
            "Il mange du&pain ici là",
        ),
        (Some("  multi\n  line \t {{c1::x}} "), "multi line x"),
        (Some("{{c1::l'été::saison}}"), "l'été"),
        (None, ""),
    ] {
        assert_eq!(tts_text(src), out, "{src:?}");
    }
}

#[test]
fn test_file_name_and_hash() {
    let h = text_hash(Some("Il {{c1::mange}}."), "");
    assert_eq!(h, text_hash(Some("Il <b>{{c1::mange::x}}</b>."), ""));
    assert_ne!(h, text_hash(Some("Il {{c1::mangeons}}."), ""));
    assert_eq!(
        audio_filename(7, &h),
        format!("pinkcards_7_{}.mp3", &h[..8])
    );
    let digest = sha1::Sha1::digest(b"Il mange.");
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(h, hex);
}

#[test]
fn test_tts_enabled_logic() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tsettings(tmp.path());
    let u = |o: Value| UserSettings::new(base.clone(), obj(o));
    let d = u(json!({}));
    assert!(d.tts_enabled(Some("fr")) && !d.tts_enabled(Some("pl")) && !d.tts_enabled(Some("en")));
    assert!(!d.tts_enabled(Some("de")) && !d.tts_enabled(None));
    assert!(!u(json!({"languages.pl.audio": true})).tts_enabled(Some("pl"))); // enabled but no voice
    assert!(
        u(json!({"languages.pl.audio": true, "languages.pl.voice": "X"})).tts_enabled(Some("pl"))
    );
    let nomodel =
        u(json!({"languages.pl.audio": true, "languages.pl.voice": "X", "tts.model": ""}));
    assert!(!nomodel.tts_enabled(Some("fr")) && !nomodel.tts_enabled(Some("pl")));
    assert!(!u(json!({"tts.model": "m", "languages.fr.audio": false})).tts_enabled(Some("fr")));
    let defaults = UserSettings::defaults(Arc::new(Settings::default()));
    assert!(!defaults.tts_enabled(Some("fr"))); // defaults: everything off
    assert!(base.tts_enabled(Some("fr")) && !Settings::default().tts_enabled(Some("fr")));
}

// ---------- OpenRouter client ----------

fn client(
    s: &Arc<Settings>,
    replies: Vec<Reply>,
) -> (
    OpenRouterTts,
    Arc<std::sync::Mutex<Vec<anki_cloze::http::HttpRequest>>>,
) {
    let (t, sent) = scripted(replies);
    (OpenRouterTts::new(s.clone(), t).without_backoff(), sent)
}

fn audio(ctype: &str, body: &[u8]) -> Reply {
    let mut r = HttpResponse::bytes(200, ctype, body.to_vec());
    r.status = 200;
    Reply::Raw(r)
}

fn ud(s: &Arc<Settings>) -> UserSettings {
    UserSettings::defaults(s.clone())
}

#[tokio::test]
async fn test_client_gemini_pcm_converted_to_mp3() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let pcm: Vec<u8> = b"\x00\x01".repeat(24000);
    let (c, sent) = client(&s, vec![audio("audio/pcm;rate=24000;channels=1", &pcm)]);
    let out = c
        .synthesize(&SpeechRequest::new("Il mange.", "fr"), &ud(&s))
        .await
        .unwrap();
    let reqs = sent.lock().unwrap().clone();
    assert_eq!(reqs.len(), 1);
    assert_eq!(
        reqs[0].json(),
        json!({"model": "google/test-tts", "input": "Il mange.", "voice": "Kore", "response_format": "pcm"})
    );
    assert_eq!(reqs[0].header_value("authorization"), Some("Bearer k"));
    assert!(out.starts_with(b"ID3") || out[0] == 0xFF);
    assert_eq!(out, pcm_to_mp3(&pcm, 24000, 1, 64).unwrap());
}

#[tokio::test]
async fn test_client_non_google_asks_mp3_and_passes_through() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let u = UserSettings::new(s.clone(), obj(json!({"tts.model": "other/tts"})));
    let (c, sent) = client(&s, vec![audio("audio/mpeg", MP3)]);
    assert_eq!(
        c.synthesize(&SpeechRequest::new("x", "fr"), &u)
            .await
            .unwrap(),
        MP3
    );
    assert_eq!(bodies(&sent)[0]["response_format"], json!("mp3"));
}

#[tokio::test]
async fn test_client_retries_5xx_and_network_errors_but_not_4xx() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let u = UserSettings::new(s.clone(), obj(json!({"tts.model": "other/tts"})));
    let req = SpeechRequest::new("x", "fr");
    let (c, sent) = client(
        &s,
        vec![
            Reply::Status(503),
            Reply::NetErr,
            Reply::Status(502),
            audio("audio/mpeg", MP3),
        ],
    );
    assert_eq!(c.synthesize(&req, &u).await.unwrap(), MP3);
    assert_eq!(sent.lock().unwrap().len(), 4);

    let (c, sent) = client(
        &s,
        vec![Reply::Raw(HttpResponse::json(
            401,
            &json!({"error": {"message": "no key"}}),
        ))],
    );
    let e = c.synthesize(&req, &u).await.unwrap_err();
    assert!(e.0.contains("401: no key"), "{}", e.0);
    assert_eq!(sent.lock().unwrap().len(), 1);

    let (c, sent) = client(&s, (0..6).map(|_| Reply::Status(500)).collect());
    assert!(c.synthesize(&req, &u).await.is_err());
    assert_eq!(sent.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn test_client_rejects_json_body_and_missing_voice() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let (c, _) = client(
        &s,
        vec![Reply::Raw(HttpResponse::json(200, &json!({"oops": 1})))],
    );
    let e = c
        .synthesize(&SpeechRequest::new("x", "fr"), &ud(&s))
        .await
        .unwrap_err();
    assert!(e.0.contains("no audio"), "{}", e.0);
    let e = c
        .synthesize(&SpeechRequest::new("x", "pl"), &ud(&s))
        .await
        .unwrap_err();
    assert!(e.0.contains("not configured"), "{}", e.0);
}

#[tokio::test]
async fn test_health_is_part_of_openrouter_check_only() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let models = json!({"data": [{"id": "google/test-tts", "supported_voices": ["Kore"]}]});
    let models_reply = || Reply::Raw(HttpResponse::json(200, &models));
    let (tts, _) = client(&s, vec![models_reply(), models_reply(), models_reply()]);
    assert_eq!(tts.health(&ud(&s)).await, (true, "ok".to_string()));
    let nope = UserSettings::new(s.clone(), obj(json!({"languages.fr.voice": "Nope"})));
    tts.invalidate_cache();
    let (ok, msg) = tts.health(&nope).await;
    assert!(!ok && msg.contains("fr"), "{msg}");

    let st = store(&s).await;
    st.set_setting("languages.fr.voice", &json!("Nope"))
        .await
        .unwrap();
    let svc = Service::new(
        s.clone(),
        st,
        Vec::new(),
        FakeGen::new(),
        None,
        Some(Arc::new(tts)),
    );
    let status = anki_cloze::status::collect_status(&svc).await.unwrap();
    let keys: Vec<&String> = status["checks"].as_object().unwrap().keys().collect();
    assert_eq!(keys, vec!["anki", "openrouter"]); // no separate TTS pill
    assert_eq!(status["checks"]["openrouter"]["ok"], json!(false));
}

// ---------- approve / cache ----------

#[tokio::test]
async fn test_approve_generates_audio_for_fr_only() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, tts) = make(tmp.path(), None, None).await;
    let cs = cards(&svc).await;
    let r = svc
        .approve(&[id(&cs["fr"]), id(&cs["pl"])], &none(), None)
        .await
        .unwrap();
    assert_eq!(ids(&r["approved"]).len(), 2);
    assert_eq!(tts.langs(), vec!["fr"]);
    assert_eq!(tts.texts()[0], "On skoczył."); // filled-in answer, no cloze markup
    let cs = cards(&svc).await;
    let (fr, pl) = (&cs["fr"], &cs["pl"]);
    let h = text_hash(Some(s(fr, "text")), "");
    assert_eq!(s(fr, "audio_file"), audio_filename(id(fr), &h));
    assert_eq!(s(fr, "audio_text_hash"), h);
    assert!(
        std::fs::read(svc.s.audio_dir().join(s(fr, "audio_file")))
            .unwrap()
            .starts_with(MP3)
    );
    assert_eq!(s(fr, "audio_model"), "google/test-tts");
    assert_eq!(s(fr, "audio_voice"), "Kore");
    assert!(!s(fr, "audio_at").is_empty());
    assert_eq!(pl["audio_file"], Value::Null);
    assert_eq!(pl["audio_error"], Value::Null);
    let ev = events(
        &svc.store,
        "SELECT event FROM events WHERE entity='card' AND event LIKE 'audio%'",
    )
    .await;
    assert_eq!(ev, vec!["audio_generated"]);
}

#[tokio::test]
async fn test_tts_failure_does_not_block_approval() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), Some(FakeTts::failing("HTTP 500: kaput")), None).await;
    let fid = id(&cards(&svc).await["fr"]);
    let r = svc.approve(&[fid], &none(), None).await.unwrap();
    assert_eq!(ids(&r["approved"]), vec![fid]);
    assert!(
        r["audio_errors"].as_object().is_some_and(|m| !m.is_empty())
            || r["audio_errors"].as_array().is_some_and(|a| !a.is_empty())
    );
    let c = card(&svc, fid).await;
    assert_eq!(c["status"], json!("approved"));
    assert!(s(&c, "audio_error").contains("kaput"));
    assert_eq!(c["audio_file"], Value::Null);
    assert_eq!(
        count(
            &svc.store,
            "SELECT count(*) FROM events WHERE event='audio_failed'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn test_hash_cache_and_edit_invalidation() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, tts) = make(tmp.path(), None, None).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    let first = s(&card(&svc, fid).await, "audio_file").to_string();
    svc.edit(
        fid,
        &obj(json!({"translation": "Он <b>прыгнул</b> вчера."})),
    )
    .await
    .unwrap();
    assert_eq!(card(&svc, fid).await["status"], json!("generated"));
    svc.approve(&[fid], &none(), None).await.unwrap();
    assert_eq!(tts.n(), 1);
    assert_eq!(s(&card(&svc, fid).await, "audio_file"), first);

    svc.edit(fid, &obj(json!({"text": "On {{c1::skoczył}} hier."})))
        .await
        .unwrap();
    svc.approve(&[fid], &none(), None).await.unwrap();
    let c = card(&svc, fid).await;
    assert_eq!(tts.n(), 2);
    assert_ne!(s(&c, "audio_file"), first);
    assert_eq!(tts.texts()[1], "On skoczył hier.");
    assert!(!svc.audio_path(&first).exists()); // stale file removed
    assert!(svc.audio_path(s(&c, "audio_file")).exists());
}

#[tokio::test]
async fn test_missing_file_is_regenerated_on_approve() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, tts) = make(tmp.path(), None, None).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    std::fs::remove_file(svc.audio_path(s(&card(&svc, fid).await, "audio_file"))).unwrap();
    svc.ensure_audio(fid, false, None).await.unwrap();
    assert_eq!(tts.n(), 2);
}

#[tokio::test]
async fn test_disabled_language_clears_audio_error() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), Some(FakeTts::failing("x")), None).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    assert!(!s(&card(&svc, fid).await, "audio_error").is_empty());
    set(&svc, "languages.fr.audio", json!(false)).await;
    svc.ensure_audio(fid, false, None).await.unwrap();
    assert_eq!(card(&svc, fid).await["audio_error"], Value::Null);
}

// ---------- regenerate ----------

#[tokio::test]
async fn test_regenerate_audio_approved() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, tts) = make(tmp.path(), None, None).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    let old = s(&card(&svc, fid).await, "audio_file").to_string();
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tts.n(), 2); // ignores the cache
    assert_eq!(r.anki, Value::Null);
    assert_eq!(s(&r.card, "audio_file"), old); // same text -> same name, content replaced
    assert!(std::fs::read(svc.audio_path(&old)).unwrap().ends_with(b"2"));
}

#[tokio::test]
async fn test_regenerate_audio_refused_for_wrong_status_or_language() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), None, None).await;
    let cs = cards(&svc).await;
    assert!(
        svc.regenerate_audio(id(&cs["fr"]), &none(), None)
            .await
            .is_err()
    ); // still "generated"
    svc.approve(&[id(&cs["pl"])], &none(), None).await.unwrap();
    let e = svc
        .regenerate_audio(id(&cs["pl"]), &none(), None)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("not enabled"), "{e}");
}

#[tokio::test]
async fn test_regenerate_audio_failure_keeps_old_audio() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, tts) = make(tmp.path(), None, None).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    tts.set_fail(Some("down"));
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    let c = card(&svc, fid).await;
    assert!(s(&r.card, "audio_error").contains("down"));
    assert!(!s(&c, "audio_file").is_empty());
    assert!(svc.audio_valid(&c, &svc.us().await.unwrap()));
}

#[tokio::test]
async fn test_regenerate_audio_sent_card_updates_anki() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (svc, _) = make(tmp.path(), None, Some(fake.clone())).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.push(&none(), None).await.unwrap();
    let sent = card(&svc, fid).await;
    assert_eq!(sent["status"], json!("sent"));
    assert_eq!(sent["anki_note_id"], json!(123));
    fake.clear();

    // the sentence was edited after sending -> new hash -> new file name
    svc.store
        .update_card(fid, vec![("text", json!("On {{c1::skoczył}} hier."))])
        .await
        .unwrap();
    let old = s(&sent, "audio_file").to_string();
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    let new = s(&r.card, "audio_file").to_string();
    assert_ne!(new, old);
    assert_eq!(r.anki, json!({"updated": true}));
    assert!(svc.audio_path(&new).exists() && !svc.audio_path(&old).exists());
    assert_eq!(
        fake.names(),
        vec!["storeMediaFile", "updateNoteFields", "deleteMediaFile"]
    );
    let calls = fake.calls();
    let (store_p, upd, dele) = (&calls[0].1, &calls[1].1, &calls[2].1);
    assert_eq!(store_p["filename"], json!(new));
    let data = base64::engine::general_purpose::STANDARD
        .decode(store_p["data"].as_str().unwrap())
        .unwrap();
    assert!(data.starts_with(MP3));
    assert_eq!(
        upd,
        &json!({"note": {"id": 123, "fields": {"Audio": format!("[sound:{new}]")}}})
    );
    assert_eq!(dele, &json!({"filename": old}));
}

#[tokio::test]
async fn test_regenerate_audio_sent_card_anki_down_reports_error() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (mut svc, _) = make(tmp.path(), None, Some(fake)).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.push(&none(), None).await.unwrap();
    svc.anki = Some(anki_down(&svc.s));
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki["updated"], json!(false));
    assert!(r.anki["error"].as_str().is_some_and(|e| !e.is_empty()));
    assert!(!s(&r.card, "audio_file").is_empty());
}

// ---------- push ----------

#[tokio::test]
async fn test_push_sets_audio_field_and_stores_media_first() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (svc, _) = make(tmp.path(), None, Some(fake.clone())).await;
    let cs = cards(&svc).await;
    svc.approve(&[id(&cs["fr"]), id(&cs["pl"])], &none(), None)
        .await
        .unwrap();
    assert_eq!(
        svc.push(&none(), None).await.unwrap(),
        json!({"sent": 2, "failed": 0})
    );
    let names = fake.names();
    assert_eq!(names.iter().filter(|n| *n == "storeMediaFile").count(), 1);
    assert_eq!(names.iter().filter(|n| *n == "addNote").count(), 2);
    let pos = |n: &str| names.iter().position(|x| x == n).unwrap();
    assert!(pos("storeMediaFile") < pos("addNote"));
    let fname = s(&card(&svc, id(&cs["fr"])).await, "audio_file").to_string();
    let calls = fake.calls();
    let media = calls_of(&calls, "storeMediaFile")[0];
    assert_eq!(media["filename"], json!(fname));
    let data = base64::engine::general_purpose::STANDARD
        .decode(media["data"].as_str().unwrap())
        .unwrap();
    assert!(data.starts_with(MP3));
    let by_deck: Map<String, Value> = fake
        .added()
        .iter()
        .map(|n| {
            (
                n["deckName"].as_str().unwrap().to_string(),
                n["fields"].clone(),
            )
        })
        .collect();
    assert_eq!(
        by_deck["French"]["Audio"],
        json!(format!("[sound:{fname}]"))
    );
    assert_eq!(by_deck["Polish"]["Audio"], json!(""));
    assert!(
        !by_deck["French"]["Text"]
            .as_str()
            .unwrap()
            .contains("[sound:")
    ); // never on the front
}

#[tokio::test]
async fn test_push_generates_missing_audio_first() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (svc, tts) = make(tmp.path(), None, Some(fake.clone())).await;
    let fid = id(&cards(&svc).await["fr"]);
    set(&svc, "languages.fr.audio", json!(false)).await; // approve while audio is off ...
    svc.approve(&[fid], &none(), None).await.unwrap();
    assert_eq!(tts.n(), 0);
    set(&svc, "languages.fr.audio", json!(true)).await; // ... then turn it on before pushing
    assert_eq!(svc.push(&none(), None).await.unwrap()["sent"], json!(1));
    assert_eq!(tts.n(), 1);
    assert!(
        fake.added()[0]["fields"]["Audio"]
            .as_str()
            .unwrap()
            .starts_with("[sound:pinkcards_")
    );
}

#[tokio::test]
async fn test_push_refuses_cards_whose_audio_is_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (svc, tts) = make(
        tmp.path(),
        Some(FakeTts::failing("quota")),
        Some(fake.clone()),
    )
    .await;
    let cs = cards(&svc).await;
    svc.approve(&[id(&cs["fr"]), id(&cs["pl"])], &none(), None)
        .await
        .unwrap();
    assert_eq!(
        svc.push(&none(), None).await.unwrap(),
        json!({"sent": 1, "failed": 1})
    ); // pl still goes through
    let c = card(&svc, id(&cs["fr"])).await;
    assert_eq!(c["status"], json!("failed"));
    assert!(s(&c, "error").starts_with("audio missing: ") && s(&c, "error").contains("quota"));
    let decks: Vec<Value> = fake.added().iter().map(|n| n["deckName"].clone()).collect();
    assert_eq!(decks, vec![json!("Polish")]);

    // the user fixes it with "Regenerate audio" (allowed for failed cards with content) and pushes again
    tts.set_fail(None);
    svc.regenerate_audio(id(&cs["fr"]), &none(), None)
        .await
        .unwrap();
    assert_eq!(
        svc.push(&none(), None).await.unwrap(),
        json!({"sent": 1, "failed": 0})
    );
}

// ---------- AnkiConnect startup check ----------

#[tokio::test]
async fn test_check_reports_missing_audio_field() {
    let tmp = tempfile::tempdir().unwrap();
    let s = tsettings(tmp.path());
    let u = ud(&s);
    let old = FakeAnki::with(
        Some(&["Text", "Expression", "Translation", "HINT", "NOTE"]),
        None,
    );
    let p = old.client(&s).check(&u).await;
    assert_eq!(
        p,
        vec![
            "add a field named Audio to note type 'Cloze' and put {{Audio}} on the back template -- see README"
        ]
    );
    assert!(FakeAnki::new().client(&s).check(&u).await.is_empty());
    assert_eq!(
        s.anki.expected_fields.last().map(String::as_str),
        Some("Audio")
    );
    assert_eq!(
        Settings::default()
            .anki
            .expected_fields
            .last()
            .map(String::as_str),
        Some("Audio")
    );
}

// ---------- apkg ----------

struct Unpacked {
    names: Vec<String>,
    media: Value,
    /// (guid, mid, flds split on \x1f)
    notes: Vec<(String, i64, Vec<String>)>,
    deck_ids: Vec<(String, i64)>,
    model_ids: Vec<i64>,
    card_dids: Vec<i64>,
}

async fn unpack(path: &Path, tmp: &Path) -> Unpacked {
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    let mut media = String::new();
    z.by_name("media")
        .unwrap()
        .read_to_string(&mut media)
        .unwrap();
    let mut col = Vec::new();
    z.by_name("collection.anki2")
        .unwrap()
        .read_to_end(&mut col)
        .unwrap();
    let db = tmp.join("unpacked.anki2");
    std::fs::write(&db, col).unwrap();
    let opts = sqlx::sqlite::SqliteConnectOptions::new().filename(&db);
    let mut conn = sqlx::SqliteConnection::connect_with(&opts).await.unwrap();
    let notes =
        sqlx::query_as::<_, (String, i64, String)>("SELECT guid, mid, flds FROM notes ORDER BY id")
            .fetch_all(&mut conn)
            .await
            .unwrap()
            .into_iter()
            .map(|(g, m, f)| (g, m, f.split('\x1f').map(str::to_string).collect()))
            .collect();
    let (decks, models): (String, String) = sqlx::query_as("SELECT decks, models FROM col")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    let decks: Value = serde_json::from_str(&decks).unwrap();
    let models: Value = serde_json::from_str(&models).unwrap();
    let card_dids = sqlx::query_as::<_, (i64,)>("SELECT DISTINCT did FROM cards ORDER BY did")
        .fetch_all(&mut conn)
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.0)
        .collect();
    conn.close().await.unwrap();
    Unpacked {
        names,
        media: serde_json::from_str(&media).unwrap(),
        notes,
        deck_ids: decks
            .as_object()
            .unwrap()
            .values()
            .map(|d| {
                (
                    d["name"].as_str().unwrap().to_string(),
                    d["id"].as_i64().unwrap(),
                )
            })
            .collect(),
        model_ids: models
            .as_object()
            .unwrap()
            .values()
            .map(|m| {
                m["id"]
                    .as_i64()
                    .or_else(|| m["id"].as_str().and_then(|s| s.parse().ok()))
                    .unwrap()
            })
            .collect(),
        card_dids,
    }
}

fn templates() -> Map<String, Value> {
    obj(json!({"Cloze": {"Front": "{{cloze:Text}}", "Back": "{{cloze:Text}}{{Audio}}"}}))
}

#[tokio::test]
async fn test_apkg_has_media_and_six_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), None, None).await;
    let cs = cards(&svc).await;
    svc.approve(&[id(&cs["fr"]), id(&cs["pl"])], &none(), None)
        .await
        .unwrap();
    let mut sink = ApkgSink::new(svc.s.clone(), Some(templates()), String::new());
    let (fr, pl) = (
        card(&svc, id(&cs["fr"])).await,
        card(&svc, id(&cs["pl"])).await,
    );
    let out = sink.push(&[fr.clone(), pl.clone()]).await.unwrap();
    assert!(out.iter().all(|o| o.ok));
    let path = sink.last_path.clone().unwrap();
    assert!(path.exists());
    let u = unpack(&path, tmp.path()).await;
    assert_eq!(u.media, json!({"0": s(&fr, "audio_file")}));
    assert!(u.names.contains(&"media".to_string()) && u.names.contains(&"0".to_string()));
    assert!(u.notes.iter().all(|n| n.2.len() == 6));
    let audio: std::collections::BTreeSet<&str> = u.notes.iter().map(|n| n.2[5].as_str()).collect();
    assert_eq!(
        audio,
        [format!("[sound:{}]", s(&fr, "audio_file")).as_str(), ""]
            .into_iter()
            .collect()
    );
    // GUIDs, deck ids and model id are the genanki ones
    for c in [&fr, &pl] {
        let g = guid_for(&[s(c, "text"), s(c, "expression")]);
        assert!(u.notes.iter().any(|n| n.0 == g), "guid {g} missing");
    }
    for deck in ["French", "Polish"] {
        assert!(
            u.deck_ids.contains(&(deck.to_string(), deck_id(deck))),
            "{:?}",
            u.deck_ids
        );
        assert!(u.card_dids.contains(&deck_id(deck)));
    }
    assert_eq!(u.model_ids, vec![svc.s.apkg.model_id]);
    assert!(u.notes.iter().all(|n| n.1 == svc.s.apkg.model_id));
}

/// A written package carries exactly the golden GUIDs / deck ids / model id produced by Python genanki.
#[tokio::test]
async fn test_apkg_package_matches_golden_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let golden: Value =
        serde_json::from_str(&std::fs::read_to_string("tests/golden/apkg.json").unwrap()).unwrap();
    let s = tsettings(tmp.path());
    let mut cards = Vec::new();
    let langs = ["fr", "pl", "ru"];
    let picked: Vec<&Value> = golden["guids"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| !g["text"].as_str().unwrap().is_empty())
        .take(3)
        .collect();
    for (i, g) in picked.iter().enumerate() {
        let deck = if i == 1 { "Polish" } else { "French" };
        cards.push(obj(json!({
            "id": i + 1, "language": langs[i], "deck": deck, "text": g["text"], "expression": g["expression"],
            "translation": "t", "hint": "", "note": "", "audio_file": null, "tags": "[]",
        })));
    }
    let mut sink = ApkgSink::new(s.clone(), Some(templates()), String::new());
    let out = sink.push(&cards).await.unwrap();
    assert!(out.iter().all(|o| o.ok), "{out:?}");
    let u = unpack(sink.last_path.as_ref().unwrap(), tmp.path()).await;
    let mut got: Vec<&str> = u.notes.iter().map(|n| n.0.as_str()).collect();
    let mut want: Vec<&str> = picked.iter().map(|g| g["guid"].as_str().unwrap()).collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
    for d in golden["deck_ids"].as_array().unwrap() {
        let name = d["name"].as_str().unwrap();
        if ["French", "Polish"].contains(&name) {
            assert!(
                u.deck_ids
                    .contains(&(name.to_string(), d["id"].as_i64().unwrap())),
                "{name}"
            );
        }
    }
    assert_eq!(u.model_ids, vec![golden["model_id"].as_i64().unwrap()]);
}

// ---------- migration ----------

#[tokio::test]
async fn test_migration_002_keeps_existing_data() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("old.db");
    {
        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true);
        let mut conn = sqlx::SqliteConnection::connect_with(&opts).await.unwrap();
        conn.execute(MIGRATIONS[0].1).await.unwrap();
        conn.execute("PRAGMA user_version=1").await.unwrap();
        conn.execute("INSERT INTO source_notes(id,source,source_id,text,fetched_at) VALUES('s:1','s','1','t','now')")
            .await
            .unwrap();
        conn.execute(
            "INSERT INTO cards(source_note_id,language,text,expression,status,created_at,updated_at) \
             VALUES('s:1','fr','Il {{c1::mange}}','manger','approved','now','now')",
        )
        .await
        .unwrap();
        conn.close().await.unwrap();
    }
    let st = Store::open(&path).await.unwrap();
    assert!(st.user_version().await.unwrap() >= 2);
    let row = st
        .query("SELECT * FROM cards", &[])
        .await
        .unwrap()
        .remove(0);
    assert_eq!(row["text"], json!("Il {{c1::mange}}"));
    assert_eq!(row["status"], json!("approved"));
    assert_eq!(row["expression"], json!("manger"));
    for col in [
        "audio_file",
        "audio_text_hash",
        "audio_model",
        "audio_voice",
        "audio_error",
        "audio_at",
    ] {
        assert_eq!(row[col], Value::Null, "{col}");
    }
    assert_eq!(count(&st, "SELECT count(*) FROM source_notes").await, 1);
    drop(st);
    Store::open(&path).await.unwrap(); // idempotent
}

// ---------- exported (.apkg) cards: note looked up in Anki ----------

async fn exported(tmp: &Path, notes: &[(i64, &str)]) -> (Service, Arc<FakeAnki>, i64) {
    let fake = FakeAnki::lookup(notes);
    let (svc, _) = make(tmp, None, Some(fake.clone())).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    // as after "Export .apkg": no anki_note_id
    svc.store
        .update_card(fid, vec![("status", json!("exported"))])
        .await
        .unwrap();
    (svc, fake, fid)
}

#[tokio::test]
async fn test_regenerate_audio_exported_finds_note_and_updates_it() {
    let tmp = tempfile::tempdir().unwrap();
    // Text in Anki has different markup/whitespace and there is an unrelated note too -> only exact text matches
    let (svc, fake, fid) = exported(
        tmp.path(),
        &[(77, "On  <b>{{c1::skoczył}}</b>."), (78, "something else")],
    )
    .await;
    assert_eq!(s(&card(&svc, fid).await, "text"), "On {{c1::skoczył}}.");
    fake.clear(); // Sync's duplicate check also calls findNotes
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki, json!({"updated": true}));
    assert_eq!(
        fake.names(),
        vec![
            "findNotes",
            "notesInfo",
            "storeMediaFile",
            "updateNoteFields"
        ]
    );
    let calls = fake.calls();
    assert_eq!(
        calls[0].1["query"],
        json!("deck:\"French\" \"Expression:skoczyć\"")
    );
    let c = card(&svc, fid).await;
    assert_eq!(c["anki_note_id"], json!(77));
    assert_eq!(c["status"], json!("exported")); // remembered, status untouched
    let upd = &calls.last().unwrap().1;
    assert_eq!(upd["note"]["id"], json!(77));
    assert_eq!(
        upd["note"]["fields"]["Audio"],
        json!(format!("[sound:{}]", s(&c, "audio_file")))
    );
    // second regenerate: the id is known, no lookup
    fake.clear();
    svc.regenerate_audio(fid, &none(), None).await.unwrap();
    assert!(!fake.names().contains(&"findNotes".to_string()));
    assert!(fake.names().contains(&"updateNoteFields".to_string()));
}

#[tokio::test]
async fn test_exported_lookup_no_match_or_ambiguous_does_not_touch_anki() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, fake, fid) = exported(tmp.path(), &[]).await;
    fake.clear();
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki["updated"], json!(false));
    assert!(
        r.anki["reason"]
            .as_str()
            .unwrap()
            .contains("no matching note")
    );
    assert!(!s(&r.card, "audio_file").is_empty()); // audio still saved locally
    assert_eq!(card(&svc, fid).await["anki_note_id"], Value::Null);
    let names = fake.names();
    assert!(
        !names.contains(&"storeMediaFile".to_string())
            && !names.contains(&"updateNoteFields".to_string())
    );

    fake.set_notes(&[(1, "On {{c1::skoczył}}."), (2, "On {{c1::skoczył}}.")]);
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki["updated"], json!(false));
    assert!(r.anki["reason"].as_str().unwrap().contains("2 Anki notes"));
    assert_eq!(card(&svc, fid).await["anki_note_id"], Value::Null);
    assert!(!fake.names().contains(&"updateNoteFields".to_string()));
}

#[tokio::test]
async fn test_regenerate_notes_exported_uses_same_lookup() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::lookup(&[(5, "On {{c1::skoczył}}.")]);
    let mut st = tts_settings(tmp.path(), "t.db", "test/model");
    details_on(&mut st, &[("fr", true)]);
    let s_ = Arc::new(st);
    let store_ = store(&s_).await;
    let g = FakeGen::det(
        json!({"contractions": [{"form": "qu'il", "parts": "que + il"}], "words": [],
                                "construction": null, "etymology": null}),
    );
    let notes = vec![note("S:a", "a", Some("fr"))];
    let svc = Service::new(
        s_.clone(),
        store_,
        sources(notes),
        g,
        Some(fake.client(&s_)),
        Some(FakeTts::new()),
    );
    svc.sync(&none(), None).await.unwrap();
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.store
        .update_card(fid, vec![("status", json!("exported"))])
        .await
        .unwrap();
    let r = svc
        .regenerate_details(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki, json!({"updated": true}));
    assert_eq!(r.card["status"], json!("exported"));
    let calls = fake.calls();
    let note_upd = calls_of(&calls, "updateNoteFields").pop().unwrap();
    assert_eq!(note_upd["note"]["id"], json!(5));
    assert!(
        note_upd["note"]["fields"]["NOTE"]
            .as_str()
            .unwrap()
            .contains("qu'il = que + il")
    );
}

// ---------- "note is open in Anki's editor" + resend ----------

#[tokio::test]
async fn test_editor_open_error_is_actionable_and_resend_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::lookup(&[(9, "On {{c1::skoczył}}.")]);
    *fake.open_editor.lock().unwrap() = true;
    let (svc, tts) = make(tmp.path(), None, Some(fake.clone())).await;
    let fid = id(&cards(&svc).await["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.store
        .update_card(fid, vec![("status", json!("exported"))])
        .await
        .unwrap();
    let r = svc
        .regenerate_audio(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    let tts_calls = tts.n(); // approve + regenerate
    assert_eq!(r.anki["updated"], json!(false));
    assert!(
        r.anki["error"]
            .as_str()
            .unwrap()
            .contains("open in Anki's editor"),
        "{}",
        r.anki
    );
    assert!(!s(&r.card, "audio_file").is_empty());
    assert_eq!(r.card["audio_error"], Value::Null); // local audio is fine

    *fake.open_editor.lock().unwrap() = false;
    fake.clear();
    let out = svc.resend_to_anki(fid).await.unwrap(); // no TTS call, just NOTE + Audio
    assert_eq!(out.anki, json!({"updated": true, "audio": true}));
    assert_eq!(fake.names(), vec!["storeMediaFile", "updateNoteFields"]);
    let f = fake.calls().last().unwrap().1["note"]["fields"].clone();
    let keys: std::collections::BTreeSet<&str> =
        f.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["Audio", "NOTE"].into_iter().collect());
    assert!(
        f["Audio"]
            .as_str()
            .unwrap()
            .starts_with("[sound:pinkcards_")
    );
    assert_eq!(tts.n(), tts_calls); // resend makes no TTS call
}

#[tokio::test]
async fn test_resend_refused_for_cards_not_in_anki() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), None, None).await;
    assert!(
        svc.resend_to_anki(id(&cards(&svc).await["fr"]))
            .await
            .is_err()
    );
}
