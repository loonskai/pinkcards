//! Port of `backend/tests/test_settings_prompts.py`.
//!
//! Python's `UserSettings` reads the database on every property access; the Rust one is a snapshot, so the
//! tests take a fresh `svc.us()` after each change where Python re-read the same object.
mod common;

use anki_cloze::config::Settings;
use anki_cloze::generator::openrouter::OpenRouterGenerator;
use anki_cloze::generator::prompt::{DETAILS_SYSTEM, SYSTEM_V1};
use anki_cloze::http::{HttpResponse, MockTransport};
use anki_cloze::service::Service;
use anki_cloze::store::{MIGRATIONS, Store};
use anki_cloze::tts::Tts;
use anki_cloze::tts::base::{audio_filename, text_hash};
use anki_cloze::tts::openrouter::OpenRouterTts;
use common::*;
use serde_json::{Value, json};
use sqlx::{Connection, Executor};
use std::sync::{Arc, Mutex};

fn ssettings(tmp: &std::path::Path) -> Settings {
    let mut s = tts_settings(tmp, "s.db", "test/gen-model");
    details_on(&mut s, &[("fr", true), ("pl", false), ("en", false)]);
    s
}

async fn svc_with(
    s: Settings,
    notes: Vec<anki_cloze::models::SourceNoteIn>,
    g: Arc<dyn anki_cloze::generator::Generator>,
    tts: Option<Arc<dyn Tts>>,
) -> Service {
    let s = Arc::new(s);
    let st = store(&s).await;
    let src = if notes.is_empty() {
        vec![]
    } else {
        sources(notes)
    };
    Service::new(s, st, src, g, None, tts)
}

fn err(r: anki_cloze::error::Result<Value>) -> String {
    r.expect_err("expected an error").to_string()
}

// ---------- settings fallback, override, reset ----------

#[tokio::test]
async fn test_settings_fallback_override_and_reset() {
    let tmp = tempfile::tempdir().unwrap();
    let svc = svc_with(ssettings(tmp.path()), vec![], FakeGen::new(), None).await;

    let d = svc.us().await.unwrap().dump();
    assert_eq!(d["values"]["languages.fr.deck"], json!("French"));
    assert_eq!(d["values"]["languages.fr.details"], json!(true));
    assert_eq!(d["values"]["languages.pl.audio"], json!(false));
    assert_eq!(d["values"]["languages.fr.voice"], json!("Kore"));
    assert_eq!(d["values"]["languages.fr.voice_instruction"], json!(""));
    assert_eq!(d["values"]["generator.model"], json!("test/gen-model"));
    assert_eq!(d["overridden"], json!([]));

    svc.update_settings(
        &json!({"languages.pl.details": true, "languages.fr.voice_instruction": "Speak slowly"}),
    )
    .await
    .unwrap();
    let us = svc.us().await.unwrap();
    assert!(us.details_enabled(Some("pl")));
    assert_eq!(us.tts_voice_instruction(Some("fr")), "Speak slowly");
    let mut ov: Vec<String> = serde_json::from_value(us.dump()["overridden"].clone()).unwrap();
    ov.sort();
    assert_eq!(
        ov,
        vec!["languages.fr.voice_instruction", "languages.pl.details"]
    );

    svc.reset_setting("languages.pl.details").await.unwrap();
    let us = svc.us().await.unwrap();
    assert!(!us.details_enabled(Some("pl")));
    assert_eq!(
        us.dump()["overridden"],
        json!(["languages.fr.voice_instruction"])
    );

    let evs = events(
        &svc.store,
        "SELECT event FROM events WHERE entity='setting' ORDER BY id",
    )
    .await;
    assert_eq!(evs, vec!["updated", "updated", "reset"]);
}

#[tokio::test]
async fn test_settings_validation_rejects_bad_keys_and_types() {
    let tmp = tempfile::tempdir().unwrap();
    let svc = svc_with(ssettings(tmp.path()), vec![], FakeGen::new(), None).await;
    assert!(
        err(svc
            .update_settings(&json!({"languages.de.deck": "German"}))
            .await)
        .contains("unknown setting")
    );
    assert!(
        err(svc
            .update_settings(&json!({"languages.fr.details": "yes"}))
            .await)
        .contains("boolean")
    );
    assert!(err(svc.update_settings(&json!({"prompts.card": "   "})).await).contains("non-empty"));
}

#[tokio::test]
async fn test_model_validation_against_openrouter_api() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(ssettings(tmp.path()));
    let gen_models = json!({"data": [
        {"id": "ok/model", "supported_parameters": ["structured_outputs", "response_format"]},
        {"id": "no-so/model", "supported_parameters": ["temperature"]},
    ]});
    let tts_models =
        json!({"data": [{"id": "google/new-tts", "supported_voices": ["Kore", "Puck"]}]});
    let g = OpenRouterGenerator::new(
        s.clone(),
        MockTransport::shared(move |_| Ok(HttpResponse::json(200, &gen_models))),
    );
    let tts = Arc::new(OpenRouterTts::new(
        s.clone(),
        MockTransport::shared(move |_| Ok(HttpResponse::json(200, &tts_models))),
    ));
    let svc = svc_with((*s).clone(), vec![], Arc::new(g), Some(tts.clone())).await;

    assert!(
        err(svc
            .update_settings(&json!({"generator.model": "missing/model"}))
            .await)
        .contains("not found")
    );
    assert!(
        err(svc
            .update_settings(&json!({"generator.model": "no-so/model"}))
            .await)
        .contains("structured outputs")
    );
    svc.update_settings(&json!({"generator.model": "ok/model"}))
        .await
        .unwrap();
    assert_eq!(svc.us().await.unwrap().generator_model(), "ok/model");

    assert!(
        err(svc.update_settings(&json!({"tts.model": "bad/tts"})).await)
            .contains("not an OpenRouter speech model")
    );
    svc.update_settings(&json!({"tts.model": "google/new-tts"}))
        .await
        .unwrap();
    let us = svc.us().await.unwrap();
    assert_eq!(us.tts_model(), "google/new-tts");
    assert_eq!(
        tts.voices_for_model(None, &us).await.unwrap().unwrap(),
        json!({"model": "google/new-tts", "voices": ["Kore", "Puck"]})
    );
}

// ---------- deck change semantics ----------

#[tokio::test]
async fn test_deck_change_updates_unsent_cards_only() {
    let tmp = tempfile::tempdir().unwrap();
    let notes = vec![
        note("S:1", "a", Some("fr")),
        note("S:2", "b", Some("fr")),
        note("S:3", "c", Some("fr")),
    ];
    let svc = svc_with(ssettings(tmp.path()), notes, FakeGen::new(), None).await;
    let st = svc.store.clone();
    svc.sync(&none(), None).await.unwrap();
    let cs = st.list_cards(None, Some("fr")).await.unwrap();
    let (c1, c2, c3) = (id(&cs[0]), id(&cs[1]), id(&cs[2]));
    st.update_card(c2, vec![("status", json!("approved"))])
        .await
        .unwrap();
    st.update_card(c3, vec![("status", json!("sent"))])
        .await
        .unwrap();
    let deck = |c: Option<anki_cloze::store::Row_>| c.unwrap()["deck"].clone();

    svc.update_settings(&json!({"languages.fr.deck": "French New"}))
        .await
        .unwrap();
    assert_eq!(deck(st.get_card(c1).await.unwrap()), json!("French New"));
    assert_eq!(deck(st.get_card(c2).await.unwrap()), json!("French New"));
    assert_eq!(deck(st.get_card(c3).await.unwrap()), json!("French"));

    svc.update_settings(&json!({"languages.fr.deck": null}))
        .await
        .unwrap();
    assert_eq!(deck(st.get_card(c1).await.unwrap()), Value::Null);
    assert_eq!(deck(st.get_card(c3).await.unwrap()), json!("French"));
    let res = svc.approve(&[c1], &none(), None).await.unwrap();
    assert_eq!(res["approved"], json!([]));
    assert_eq!(
        res["refused"][c1.to_string()],
        json!("no deck for language")
    );

    st.upsert_source_notes(&[note("S:4", "d", Some("fr"))])
        .await
        .unwrap();
    let r = svc.sync(&none(), None).await.unwrap();
    assert_eq!(r["unsupported"], json!(1));
    assert_eq!(
        st.get_source_note("gsheets:S:4").await.unwrap().unwrap()["status"],
        json!("unsupported")
    );

    svc.reset_setting("languages.fr.deck").await.unwrap();
    assert_eq!(deck(st.get_card(c1).await.unwrap()), json!("French"));
    let r2 = svc.sync(&none(), None).await.unwrap();
    assert_eq!(r2["generated"], json!(1));
}

// ---------- editable prompts & byte-identical defaults ----------

#[tokio::test]
async fn test_default_prompts_are_byte_identical_to_legacy() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(ssettings(tmp.path()));
    let st = store(&s).await;
    let u = us(&st, &s).await;
    assert_eq!(u.card_system_prompt(), *SYSTEM_V1);
    assert_eq!(u.details_system_prompt(), *DETAILS_SYSTEM);
    assert_eq!(u.prompt_version().len(), 8);
}

#[tokio::test]
async fn test_edited_prompt_sent_to_openrouter_and_changes_prompt_version() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(ssettings(tmp.path()));
    let good = json!({"language": "pl", "language_confidence": "high", "language_reason": "r", "expression": "dom",
        "form_used": "domu", "is_base_form": false, "grammar": {"gender": "m", "article": null, "aspect_pair": null},
        "text": "Wracam do {{c1::domu}}.", "translation": "Я возвращаюсь <b>домой</b>.", "hint": "",
        "meaning_gloss_ru": "дом"});
    let replies = (0..4).map(|_| Reply::Content(good.clone())).collect();
    let (t, sent) = scripted(replies);
    let g = Arc::new(OpenRouterGenerator::new(s.clone(), t));
    let svc = svc_with((*s).clone(), vec![note("S:1", "dom", Some("pl"))], g, None).await;

    let default_ver = svc.us().await.unwrap().prompt_version();
    svc.update_settings(&json!({"prompts.card": "CUSTOM CARD PROMPT\n{details_rules}"}))
        .await
        .unwrap();
    let new_ver = svc.us().await.unwrap().prompt_version();
    assert_ne!(new_ver, default_ver);

    svc.sync(&none(), None).await.unwrap();
    let b = bodies(&sent);
    assert!(
        b[0]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .starts_with("CUSTOM CARD PROMPT\n")
    );
    assert_eq!(
        svc.store.list_cards(None, None).await.unwrap()[0]["prompt_version"],
        json!(new_ver)
    );
}

// ---------- voice instructions & audio hash ----------

#[tokio::test]
async fn test_voice_instruction_sent_in_api_and_invalidates_hash() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = ssettings(tmp.path());
    s.tts.model = "other/tts".into();
    let s = Arc::new(s);
    let sent: Arc<Mutex<Vec<Value>>> = Arc::default();
    let s2 = sent.clone();
    let t = MockTransport::shared(move |req| {
        s2.lock().unwrap().push(req.json());
        Ok(HttpResponse::bytes(200, "audio/mpeg", MP3.to_vec()))
    });
    let tts = Arc::new(OpenRouterTts::new(s.clone(), t));
    let svc = svc_with(
        (*s).clone(),
        vec![note("S:1", "a", Some("fr"))],
        FakeGen::new(),
        Some(tts),
    )
    .await;
    svc.sync(&none(), None).await.unwrap();
    let cid = id(&svc.store.list_cards(None, None).await.unwrap()[0]);

    svc.approve(&[cid], &none(), None).await.unwrap();
    assert!(sent.lock().unwrap()[0].get("instructions").is_none());
    let c1 = svc.store.get_card(cid).await.unwrap().unwrap();
    assert_eq!(
        c1["audio_text_hash"],
        json!(text_hash(c1["text"].as_str(), ""))
    );
    assert!(svc.audio_valid(&c1, &svc.us().await.unwrap()));

    let instr = "Read slowly, Parisian accent";
    svc.update_settings(&json!({"languages.fr.voice_instruction": instr}))
        .await
        .unwrap();
    let us = svc.us().await.unwrap();
    assert!(!svc.audio_valid(&svc.store.get_card(cid).await.unwrap().unwrap(), &us));
    let r = svc
        .regenerate_audio(cid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sent.lock().unwrap()[1]["instructions"], json!(instr));
    let c2 = r.card;
    assert_ne!(c2["audio_file"], c1["audio_file"]);
    let h = text_hash(c2["text"].as_str(), instr);
    assert_eq!(c2["audio_text_hash"], json!(h));
    assert_eq!(c2["audio_file"], json!(audio_filename(cid, &h)));
    assert!(svc.audio_valid(&c2, &us));
}

// ---------- migration 004 ----------

#[tokio::test]
async fn test_migration_004_preserves_data() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("m4.db");
    {
        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true);
        let mut conn = sqlx::SqliteConnection::connect_with(&opts).await.unwrap();
        for (v, sql) in MIGRATIONS {
            if *v <= 3 {
                conn.execute(*sql).await.unwrap();
            }
        }
        conn.execute("PRAGMA user_version=3").await.unwrap();
        conn.execute("INSERT INTO source_notes(id,source,source_id,text,fetched_at) VALUES('s:1','s','1','t','now')")
            .await
            .unwrap();
        conn.execute(
            "INSERT INTO cards(source_note_id,language,text,expression,status,prompt_version,created_at,updated_at) \
             VALUES('s:1','fr','Il {{c1::mange}}','manger','sent','v2','now','now')",
        )
        .await
        .unwrap();
        conn.close().await.unwrap();
    }
    let st = Store::open(&path).await.unwrap();
    assert!(st.user_version().await.unwrap() >= 4);
    let row = st
        .query("SELECT * FROM cards", &[])
        .await
        .unwrap()
        .remove(0);
    assert_eq!(row["prompt_version"], json!("v2"));
    st.set_setting("languages.fr.details", &json!(false))
        .await
        .unwrap();
    assert_eq!(
        Value::Object(st.get_settings().await.unwrap()),
        json!({"languages.fr.details": false})
    );
}

// ---------- AnkiConnect uses live deck mapping ----------

#[tokio::test]
async fn test_ankiconnect_check_uses_live_deck_mapping() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(ssettings(tmp.path()));
    let st = store(&s).await;
    let anki = FakeAnki::with(None, Some(&["Polish", "English", "French Live"])).client(&s);
    assert!(
        anki.check(&us(&st, &s).await)
            .await
            .iter()
            .any(|p| p.contains("French"))
    );
    st.set_setting("languages.fr.deck", &json!("French Live"))
        .await
        .unwrap();
    assert!(anki.check(&us(&st, &s).await).await.is_empty());
    assert_eq!(
        anki.deck_names().await.unwrap(),
        vec!["English", "French Live", "Polish"]
    );
}
