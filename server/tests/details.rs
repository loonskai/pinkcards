//! Port of `backend/tests/test_details.py`.
mod common;

use std::sync::Arc;

use anki_cloze::config::Settings;
use anki_cloze::generator::note::build_note;
use anki_cloze::generator::openrouter::OpenRouterGenerator;
use anki_cloze::generator::prompt::build_user_prompt;
use anki_cloze::generator::schema::{card_json_schema, details_json_schema};
use anki_cloze::generator::{GenerationRequest, Generator};
use anki_cloze::service::Service;
use anki_cloze::store::{MIGRATIONS, Store};
use common::*;
use serde_json::{Value, json};
use sqlx::{Connection, Executor};

const SRC: &str = "<div class=\"pc-source\">Notes</div>";

fn good() -> Value {
    json!({"language": "pl", "language_confidence": "high", "language_reason": "r", "expression": "dom",
           "form_used": "domu", "is_base_form": false, "grammar": {"gender": "m", "article": null, "aspect_pair": null},
           "text": "Wracam do {{c1::domu}}.", "translation": "Я возвращаюсь <b>домой</b>.", "hint": "",
           "meaning_gloss_ru": "дом"})
}

fn n(details: Option<Value>) -> String {
    build_note(
        "se rendre compte",
        false,
        Some(&json!({})),
        "gsheets",
        None,
        None,
        details.as_ref(),
    )
}

// ---------- build_note ----------

#[test]
fn test_no_details_is_identical_to_old_output_except_source_wrapper() {
    let old = ["Base form: se rendre compte", "Notes"].join("<br>");
    assert_eq!(n(None), old.replace("Notes", SRC));
    assert_eq!(
        n(Some(
            json!({"contractions": [], "words": [], "construction": null, "etymology": null})
        )),
        n(None)
    );
    assert_eq!(
        build_note("dom", true, Some(&json!({})), "gsheets", None, None, None),
        SRC
    );
}

#[test]
fn test_each_section_alone() {
    let base = "Base form: se rendre compte";
    let d = |inner: String| format!("<div class=\"pc-details\">{inner}</div>");
    let l = |t: &str| format!("<span class=\"pc-label\">{t}</span>");
    let det = details_fixture();
    assert_eq!(
        n(Some(json!({"contractions": det["contractions"]}))),
        format!(
            "{base}{}{SRC}",
            d(format!("{} qu'il = que + il · du = de + le", l("Слияния:")))
        )
    );
    assert_eq!(
        n(Some(json!({"words": det["words"]}))),
        format!(
            "{base}{}{SRC}",
            d(format!(
                "{} faut → falloir (безличный) · problème (m.)",
                l("Формы:")
            ))
        )
    );
    assert_eq!(
        n(Some(json!({"construction": det["construction"]}))),
        format!(
            "{base}{}{SRC}",
            d(format!(
                "{} после «il faut que» — subjonctif présent.",
                l("Грамматика:")
            ))
        )
    );
    assert_eq!(
        n(Some(json!({"etymology": det["etymology"]}))),
        format!(
            "{base}{}{SRC}",
            d(format!("{} rendre ← лат. reddere", l("Этимология:")))
        )
    );
}

#[test]
fn test_all_sections_together_and_order() {
    let s = n(Some(details_fixture()));
    let pos: Vec<usize> = [
        "Base form:",
        "Слияния:",
        "Формы:",
        "Грамматика:",
        "Этимология:",
        "pc-source",
    ]
    .iter()
    .map(|x| s.find(x).unwrap())
    .collect();
    let mut sorted = pos.clone();
    sorted.sort();
    assert_eq!(pos, sorted);
    assert_eq!(s.matches("<div class=\"pc-details\">").count(), 1);
    assert!(s.ends_with(SRC));
    assert_eq!(s.matches("<br>").count(), 3);
    assert!(s.starts_with("Base form: se rendre compte<div"));
}

#[test]
fn test_etymology_confidence() {
    let e = |c: &str| {
        n(Some(
            json!({"etymology": {"text_ru": "x", "confidence": c}}),
        ))
    };
    assert!(!e("low").contains("Этимология"));
    assert_eq!(e("low"), n(None));
    assert!(e("medium").contains("x (?)</div>"));
    assert!(e("high").contains("x</div>") && !e("high").contains("(?)"));
}

#[test]
fn test_forms_edge_cases() {
    let s = n(Some(json!({"words": [
        {"form": "Faut", "base": "faut", "note_ru": ""}, {"form": "", "base": "mot", "note_ru": "f."},
        {"form": "a", "base": "b", "note_ru": ""}, {"form": "", "base": "", "note_ru": "x"}]})));
    assert!(s.contains("faut · mot (f.) · a → b</div>"), "{s}");
}

#[test]
fn test_html_escaping_of_llm_text() {
    let s = n(Some(json!({
        "contractions": [{"form": "<b>x</b>", "parts": "a & b"}],
        "words": [{"form": "<i>", "base": "z", "note_ru": "<script>"}],
        "construction": {"explanation_ru": "1 < 2 & «x»"},
        "etymology": {"text_ru": "<img src=x>", "confidence": "high"}})));
    for bad in ["<b>x", "<i>", "<script>", "<img", "1 < 2"] {
        assert!(!s.contains(bad), "{bad} in {s}");
    }
    assert!(s.contains("&lt;b&gt;x&lt;/b&gt; = a &amp; b") && s.contains("1 &lt; 2 &amp; «x»"));
}

// ---------- schema / prompt / client ----------

fn walk_strict(v: &Value) {
    match v {
        Value::Object(m) => {
            if m.get("type") == Some(&json!("object")) {
                assert_eq!(m["additionalProperties"], json!(false));
                let mut req: Vec<&str> = m["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let mut props: Vec<&str> = m["properties"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(String::as_str)
                    .collect();
                req.sort();
                props.sort();
                assert_eq!(req, props, "{v}");
            }
            assert!(!(m.get("type").is_some_and(Value::is_array) && m.contains_key("enum")));
            m.values().for_each(walk_strict);
        }
        Value::Array(a) => a.iter().for_each(walk_strict),
        _ => {}
    }
}

#[test]
fn test_schemas_are_strict_and_details_nullable() {
    let card = card_json_schema();
    let det = details_json_schema();
    walk_strict(&card["schema"]);
    walk_strict(&det["schema"]);
    let top = &card["schema"];
    assert!(
        top["required"]
            .as_array()
            .unwrap()
            .contains(&json!("details"))
    );
    let any_of = &top["properties"]["details"]["anyOf"];
    assert_eq!(any_of[1], json!({"type": "null"}));
    assert_eq!(any_of[0]["type"], json!("object"));
    assert_eq!(
        det["schema"]["properties"]["etymology"]["anyOf"][1],
        json!({"type": "null"})
    );
}

#[test]
fn test_user_prompt_lists_enabled_languages() {
    let tmp = tempfile::tempdir().unwrap();
    let s = settings(tmp.path());
    let mut r = GenerationRequest::new("x", "gsheets");
    r.details_languages = Some(vec!["fr".into()]);
    assert!(
        build_user_prompt(&r).contains(
            "Produce `details` only if the card's language is one of [fr]; otherwise null."
        )
    );
    assert!(
        !build_user_prompt(&GenerationRequest::new("x", "gsheets")).contains("Details enabled")
    );
    assert_eq!(s.generator.prompt_version, "v1"); // conftest pins its own; real default is v2
    assert_eq!(Settings::default().generator.prompt_version, "v2");
}

async fn gen_setup(
    s: Settings,
    replies: Vec<Reply>,
) -> (
    OpenRouterGenerator,
    Arc<std::sync::Mutex<Vec<anki_cloze::http::HttpRequest>>>,
    anki_cloze::user_settings::UserSettings,
) {
    let s = Arc::new(s);
    let st = store(&s).await;
    let u = us(&st, &s).await;
    let (t, sent) = scripted(replies);
    (OpenRouterGenerator::new(s, t).without_backoff(), sent, u)
}

#[tokio::test]
async fn test_generate_parses_details_and_sends_v2_prompt() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = settings(tmp.path());
    details_on(&mut s, &[("fr", true)]);
    let mut reply = good();
    reply["language"] = json!("fr");
    reply["details"] = details_fixture();
    let (g, sent, u) = gen_setup(s.clone(), vec![Reply::Content(reply)]).await;
    let mut r = GenerationRequest::new("dom", "gsheets");
    r.details_languages = Some(vec!["fr".into()]);
    let card = g.generate(&r, &u).await.unwrap();
    let d = card.details.unwrap();
    assert_eq!(d.words[0].base, "falloir");
    assert_eq!(
        serde_json::to_value(d.etymology.unwrap().confidence).unwrap(),
        json!("high")
    );
    let b = &bodies(&sent)[0];
    assert!(
        b["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("DETAILS")
    );
    assert!(
        b["messages"][1]["content"]
            .as_str()
            .unwrap()
            .contains("[fr]")
    );
    let mut reply = good();
    reply["details"] = Value::Null;
    let (g, _, u) = gen_setup(s, vec![Reply::Content(reply)]).await;
    assert!(
        g.generate(&GenerationRequest::new("dom", "gsheets"), &u)
            .await
            .unwrap()
            .details
            .is_none()
    );
}

#[tokio::test]
async fn test_generate_details_separate_call_and_retries() {
    let tmp = tempfile::tempdir().unwrap();
    let s = settings(tmp.path());
    let c = obj(
        json!({"language": "fr", "text": "Il faut qu'il {{c1::rende}} ça.", "form_used": "rende",
                       "expression": "rendre", "translation": "x <b>y</b>"}),
    );
    let (g, sent, u) = gen_setup(
        s.clone(),
        vec![
            Reply::Status(503),
            Reply::Content(json!({"bad": 1})),
            Reply::Content(details_fixture()),
        ],
    )
    .await;
    let d = g.generate_details(&c, &u).await.unwrap().unwrap();
    assert_eq!(d.contractions[0].form, "qu'il");
    let b = bodies(&sent);
    assert_eq!(b.len(), 3); // 5xx retried, then schema error retried once
    let body = b.last().unwrap();
    assert_eq!(
        body["response_format"]["json_schema"]["name"],
        json!("anki_cloze_details")
    );
    let msgs = body["messages"].as_array().unwrap();
    let last = msgs[msgs.len() - 1]["content"].as_str().unwrap();
    let user = if last.contains("invalid") {
        msgs[msgs.len() - 2]["content"].as_str().unwrap()
    } else {
        last
    };
    assert!(user.contains("Il faut qu'il rende ça.") && user.contains("rendre"));
    // an all-empty answer means "nothing to say"
    let (g, _, u) = gen_setup(
        s.clone(),
        vec![Reply::Content(
            json!({"contractions": [], "words": [], "construction": null, "etymology": null}),
        )],
    )
    .await;
    assert!(g.generate_details(&c, &u).await.unwrap().is_none());
    let (g, _, u) = gen_setup(
        s,
        vec![
            Reply::Content(json!({"bad": 1})),
            Reply::Content(json!({"bad": 1})),
        ],
    )
    .await;
    assert!(g.generate_details(&c, &u).await.is_err());
}

// ---------- service ----------

fn dsettings(tmp: &std::path::Path) -> Settings {
    let mut s = settings(tmp);
    details_on(&mut s, &[("fr", true), ("pl", false)]);
    s
}

async fn make(
    tmp: &std::path::Path,
    anki: Option<Arc<FakeAnki>>,
    g: Option<Arc<FakeGen>>,
) -> (
    Service,
    Arc<FakeGen>,
    std::collections::BTreeMap<String, anki_cloze::store::Row_>,
) {
    let st_s = Arc::new(dsettings(tmp));
    let st = store(&st_s).await;
    let g = g.unwrap_or_else(|| FakeGen::det(details_fixture()));
    let notes = vec![note("S:f", "f", Some("fr")), note("S:p", "p", Some("pl"))];
    let anki = anki.map(|a| a.client(&st_s));
    let svc = Service::new(st_s, st, sources(notes), g.clone(), anki, None);
    svc.sync(&none(), None).await.unwrap();
    let cs = svc
        .store
        .list_cards(None, None)
        .await
        .unwrap()
        .into_iter()
        .map(|c| (s(&c, "language").to_string(), c))
        .collect();
    (svc, g, cs)
}

#[test]
fn test_details_enabled_helper() {
    let tmp = tempfile::tempdir().unwrap();
    let d = dsettings(tmp.path());
    assert!(d.details_enabled(Some("fr")) && !d.details_enabled(Some("pl")));
    assert!(!d.details_enabled(Some("en")) && !d.details_enabled(None));
    assert!(
        !Settings::default().details_enabled(Some("fr"))
            && Settings::default().details_languages().is_empty()
    );
    assert_eq!(d.details_languages(), vec!["fr"]);
}

#[tokio::test]
async fn test_gating_drops_details_for_disabled_language_keeps_for_enabled() {
    let tmp = tempfile::tempdir().unwrap();
    let (_svc, g, cs) = make(tmp.path(), None, None).await;
    assert_eq!(
        g.first_call().details_languages,
        Some(vec!["fr".to_string()])
    );
    let (fr, pl) = (&cs["fr"], &cs["pl"]);
    assert_eq!(fr["details"]["words"][0]["base"], json!("falloir"));
    assert!(s(fr, "note").contains("Формы:"));
    assert_eq!(pl["details"], Value::Null);
    assert!(!s(pl, "note").contains("pc-details"));
    assert_eq!(
        pl["note"],
        json!("Base form: skakać / skoczyć<br><div class=\"pc-source\">Notes</div>")
    );
    assert_eq!(fr["details_stale"], json!(0));
}

#[tokio::test]
async fn test_edit_text_marks_stale_keeps_details_through_note_rebuild() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, None).await;
    let fid = id(&cs["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    g.details_calls.lock().unwrap().clear();
    let out = svc
        .edit(
            fid,
            &obj(json!({"translation": "Он <b>прыгнул</b> иначе."})),
        )
        .await
        .unwrap();
    assert_eq!(out["details_stale"], json!(0));
    let out = svc
        .edit(fid, &obj(json!({"expression": "sauter", "grammar": {"gender": null, "article": null, "aspect_pair": null}})))
        .await
        .unwrap();
    assert_eq!(out["details_stale"], json!(0));
    assert!(s(&out, "note").contains("Формы:") && s(&out, "note").contains("Base form: sauter"));
    let old_details = svc.store.get_card(fid).await.unwrap().unwrap()["details"].clone();
    let out = svc
        .edit(fid, &obj(json!({"text": "Ça {{c1::skoczył}} vite."})))
        .await
        .unwrap();
    assert_eq!(out["details_stale"], json!(1));
    assert_eq!(out["status"], json!("generated"));
    assert_eq!(
        svc.store.get_card(fid).await.unwrap().unwrap()["details"],
        old_details
    );
    assert!(g.details_calls().is_empty()); // not rebuilt automatically
    // saving the same text again does not mark anything
    let pl = &cs["pl"];
    let other = svc
        .edit(id(pl), &obj(json!({"text": pl["text"]})))
        .await
        .unwrap();
    assert_eq!(other["details_stale"], json!(0));
}

#[tokio::test]
async fn test_approving_stale_card_regenerates_details_first() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, None).await;
    let fid = id(&cs["fr"]);
    svc.edit(fid, &obj(json!({"text": "Ça {{c1::skoczył}} vite."})))
        .await
        .unwrap();
    assert_eq!(
        svc.approve(&[fid], &none(), None).await.unwrap()["approved"],
        json!([fid])
    );
    assert_eq!(g.details_calls(), vec![fid]);
    let c = svc.store.get_card(fid).await.unwrap().unwrap();
    assert_eq!(c["status"], json!("approved"));
    assert_eq!(c["details_stale"], json!(0));
    assert!(s(&c, "note").contains("NEW"));
}

#[tokio::test]
async fn test_approving_stale_card_refused_if_details_fail() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, Some(FakeGen::det(details_fixture()))).await;
    let fid = id(&cs["fr"]);
    svc.edit(fid, &obj(json!({"text": "Ça {{c1::skoczył}} vite."})))
        .await
        .unwrap();
    g.set_det(json!("boom"));
    let r = svc.approve(&[fid], &none(), None).await.unwrap();
    assert_eq!(r["approved"], json!([]));
    assert!(
        r["refused"][fid.to_string()]
            .as_str()
            .unwrap()
            .contains("stale")
    );
    assert_eq!(
        svc.store.get_card(fid).await.unwrap().unwrap()["status"],
        json!("generated")
    );
}

#[tokio::test]
async fn test_approving_stale_card_in_disabled_language_skips_details() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, None).await;
    let pid = id(&cs["pl"]);
    svc.store
        .update_card(pid, vec![("details_stale", json!(1))])
        .await
        .unwrap();
    assert_eq!(
        svc.approve(&[pid], &none(), None).await.unwrap()["approved"],
        json!([pid])
    );
    assert!(g.details_calls().is_empty());
}

#[tokio::test]
async fn test_regenerate_details_approved_keeps_status_and_rebuilds_note() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _g, cs) = make(tmp.path(), None, None).await;
    let fid = id(&cs["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.store
        .update_card(fid, vec![("details_stale", json!(1))])
        .await
        .unwrap();
    let before = svc.store.get_card(fid).await.unwrap().unwrap();
    let r = svc
        .regenerate_details(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    let c = &r.card;
    assert_eq!(r.anki, Value::Null);
    assert_eq!(c["status"], json!("approved"));
    assert_eq!(c["text"], before["text"]);
    assert_eq!(c["details_stale"], json!(0));
    assert_eq!(c["details"]["etymology"]["text_ru"], json!("NEW"));
    assert!(
        s(c, "note").contains("NEW")
            && c["note"] != before["note"]
            && s(c, "note").starts_with("Base form")
    );
    assert_eq!(
        count(
            &svc.store,
            "SELECT count(*) FROM events WHERE event='details_regenerated'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn test_regenerate_details_refusals_and_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, None).await;
    let e = svc
        .regenerate_details(id(&cs["pl"]), &none(), None)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("not enabled"), "{e}");
    let fid = id(&cs["fr"]);
    svc.store
        .update_card(fid, vec![("status", json!("rejected"))])
        .await
        .unwrap();
    assert!(svc.regenerate_details(fid, &none(), None).await.is_err());
    svc.store
        .update_card(fid, vec![("status", json!("generated"))])
        .await
        .unwrap();
    let before = svc.store.get_card(fid).await.unwrap().unwrap()["note"].clone();
    g.set_det(json!("boom"));
    let r = svc
        .regenerate_details(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.error.as_deref(), Some("llm down"));
    assert_eq!(
        svc.store.get_card(fid).await.unwrap().unwrap()["note"],
        before
    );
}

#[tokio::test]
async fn test_regenerate_details_sent_card_updates_anki_note_field() {
    let tmp = tempfile::tempdir().unwrap();
    let fake = FakeAnki::new();
    let (mut svc, _g, cs) = make(tmp.path(), Some(fake.clone()), None).await;
    let fid = id(&cs["fr"]);
    svc.approve(&[fid], &none(), None).await.unwrap();
    svc.push(&none(), None).await.unwrap();
    let sent = svc.store.get_card(fid).await.unwrap().unwrap();
    assert_eq!(sent["status"], json!("sent"));
    assert_eq!(sent["anki_note_id"], json!(123));
    assert!(
        fake.added()[0]["fields"]["NOTE"]
            .as_str()
            .unwrap()
            .contains("Формы:")
    );
    fake.clear();
    let r = svc
        .regenerate_details(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki, json!({"updated": true}));
    assert_eq!(r.card["status"], json!("sent"));
    assert_eq!(
        fake.calls(),
        vec![(
            "updateNoteFields".to_string(),
            json!({"note": {"id": 123, "fields": {"NOTE": r.card["note"]}}})
        )]
    );
    assert!(s(&r.card, "note").contains("NEW"));
    // Anki down: card is still updated locally, result says so
    svc.anki = Some(anki_down(&svc.s));
    let r = svc
        .regenerate_details(fid, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.anki["updated"], json!(false));
    assert!(r.anki["error"].as_str().is_some_and(|e| !e.is_empty()));
    assert_eq!(r.card["details_stale"], json!(0));
}

#[tokio::test]
async fn test_full_regenerate_replaces_details() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, g, cs) = make(tmp.path(), None, None).await;
    let mut det = details_fixture();
    det["words"] = json!([]);
    det["etymology"] = Value::Null;
    g.set_det(det);
    let out = svc
        .regenerate(id(&cs["fr"]), None, None, &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(out["details"]["words"], json!([]));
    assert!(!s(&out, "note").contains("Формы"));
    assert_eq!(out["details_stale"], json!(0));
}

#[tokio::test]
async fn test_change_language_to_disabled_drops_details() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _g, cs) = make(tmp.path(), None, None).await;
    let out = svc
        .change_language(id(&cs["fr"]), "pl", &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(out["language"], json!("pl"));
    assert_eq!(out["details"], Value::Null);
    assert!(!s(&out, "note").contains("pc-details"));
}

// ---------- migration ----------

#[tokio::test]
async fn test_migration_003_keeps_existing_data() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("old.db");
    {
        let opts = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true);
        let mut conn = sqlx::SqliteConnection::connect_with(&opts).await.unwrap();
        for (v, sql) in MIGRATIONS {
            if *v <= 2 {
                conn.execute(*sql).await.unwrap();
            }
        }
        conn.execute("PRAGMA user_version=2").await.unwrap();
        conn.execute("INSERT INTO source_notes(id,source,source_id,text,fetched_at) VALUES('s:1','s','1','t','now')")
            .await
            .unwrap();
        conn.execute(
            "INSERT INTO cards(source_note_id,language,text,expression,note,status,audio_file,created_at,updated_at) \
             VALUES('s:1','fr','Il {{c1::mange}}','manger','Base form: x<br>Notes','sent','a.mp3','now','now')",
        )
        .await
        .unwrap();
        conn.close().await.unwrap();
    }
    let st = Store::open(&path).await.unwrap();
    assert!(st.user_version().await.unwrap() >= 3);
    let row = st
        .query("SELECT * FROM cards", &[])
        .await
        .unwrap()
        .remove(0);
    assert_eq!(row["note"], json!("Base form: x<br>Notes"));
    assert_eq!(row["audio_file"], json!("a.mp3"));
    assert_eq!(row["status"], json!("sent"));
    assert_eq!(row["details"], Value::Null);
    assert_eq!(row["details_stale"], json!(0));
    drop(st);
    Store::open(&path).await.unwrap(); // idempotent
}
