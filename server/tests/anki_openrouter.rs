//! Port of `backend/tests/test_anki_openrouter.py`.
mod common;

use anki_cloze::generator::openrouter::OpenRouterGenerator;
use anki_cloze::generator::schema::card_json_schema;
use anki_cloze::generator::{GenerationRequest, Generator};
use anki_cloze::http::{HttpResponse, MockTransport};
use anki_cloze::sinks::ankiconnect::AnkiConnect;
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn good() -> Value {
    json!({"language": "pl", "language_confidence": "high", "language_reason": "r", "expression": "dom",
           "form_used": "domu", "is_base_form": false, "grammar": {"gender": "m", "article": null, "aspect_pair": null},
           "text": "Wracam do {{c1::domu}}.", "translation": "Я возвращаюсь <b>домой</b>.", "hint": "",
           "meaning_gloss_ru": "дом"})
}

async fn setup() -> (
    tempfile::TempDir,
    Arc<anki_cloze::config::Settings>,
    anki_cloze::user_settings::UserSettings,
) {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(settings(tmp.path()));
    let st = store(&s).await;
    let u = us(&st, &s).await;
    (tmp, s, u)
}

fn gen_with(
    s: &Arc<anki_cloze::config::Settings>,
    replies: Vec<Reply>,
) -> (
    OpenRouterGenerator,
    std::sync::Arc<std::sync::Mutex<Vec<anki_cloze::http::HttpRequest>>>,
) {
    let (t, sent) = scripted(replies);
    (
        OpenRouterGenerator::new(s.clone(), t).without_backoff(),
        sent,
    )
}

fn req(lang: Option<&str>) -> GenerationRequest {
    let mut r = GenerationRequest::new("dom", "gsheets");
    r.language_hint = lang.map(str::to_string);
    r
}

#[tokio::test]
async fn test_request_shape_and_success() {
    let (_t, s, u) = setup().await;
    let (g, sent) = gen_with(&s, vec![Reply::Content(good())]);
    let card = g.generate(&req(Some("pl")), &u).await.unwrap();
    assert_eq!(card.form_used, "domu");
    let b = &bodies(&sent)[0];
    assert_eq!(b["response_format"]["json_schema"]["strict"], json!(true));
    assert_eq!(b["provider"], json!({"require_parameters": true}));
    assert_eq!(b["model"], json!("test/model"));
}

#[tokio::test]
async fn test_validation_failure_retries_once_then_fails() {
    let (_t, s, u) = setup().await;
    let mut bad = good();
    bad["text"] = json!("no cloze");
    let (g, sent) = gen_with(
        &s,
        vec![Reply::Content(bad.clone()), Reply::Content(good())],
    );
    assert_eq!(g.generate(&req(None), &u).await.unwrap().expression, "dom");
    assert_eq!(bodies(&sent).len(), 2);
    let (g, sent) = gen_with(&s, vec![Reply::Content(bad.clone()), Reply::Content(bad)]);
    assert!(g.generate(&req(None), &u).await.is_err());
    assert_eq!(bodies(&sent).len(), 2);
}

#[tokio::test]
async fn test_404_error_shows_openrouter_message() {
    let (_t, s, u) = setup().await;
    let t = MockTransport::shared(|_| {
        Ok(HttpResponse::json(
            404,
            &json!({"error": {"message": "No endpoints found that can handle the requested parameters."}}),
        ))
    });
    let g = OpenRouterGenerator::new(s.clone(), t).without_backoff();
    let e = g.generate(&req(None), &u).await.unwrap_err().0;
    let i = e.find("No endpoints found").expect(&e);
    assert!(e[i..].contains("test/model"), "{e}");
}

#[tokio::test]
async fn test_5xx_retried() {
    let (_t, s, u) = setup().await;
    let (g, sent) = gen_with(
        &s,
        vec![
            Reply::Status(503),
            Reply::Status(502),
            Reply::Content(good()),
        ],
    );
    assert_eq!(g.generate(&req(None), &u).await.unwrap().language, "pl");
    assert_eq!(bodies(&sent).len(), 3);
}

#[tokio::test]
async fn test_startup_checks() {
    let (_t, s, u) = setup().await;
    assert!(FakeAnki::new().client(&s).check(&u).await.is_empty());
    let p = FakeAnki::with(Some(&["Text", "Back Extra"]), None)
        .client(&s)
        .check(&u)
        .await;
    assert!(p.iter().any(|x| x.contains("clash")), "{p:?}");
    let p = FakeAnki::with(None, Some(&["Polish", "English"]))
        .client(&s)
        .check(&u)
        .await;
    assert!(p.iter().any(|x| x.contains("French")), "{p:?}");
}

#[tokio::test]
async fn test_push_blocked_on_mismatch_and_validates_cloze() {
    let (_t, s, u) = setup().await;
    assert!(
        FakeAnki::with(Some(&["Text"]), None)
            .client(&s)
            .push(&[], &u, None)
            .await
            .is_err()
    );
    let fake = FakeAnki::new();
    let card = obj(
        json!({"id": 1, "text": "Wracam do {{c1::domu}}.", "expression": "dom", "translation": "<b>x</b>",
                          "hint": "", "note": "n", "deck": "Polish", "tags": ["auto"]}),
    );
    let mut c2 = card.clone();
    c2.insert("id".into(), json!(2));
    c2.insert("text".into(), json!("{{c2::x}}"));
    let res = fake.client(&s).push(&[card, c2], &u, None).await.unwrap();
    assert!(res[0].ok && res[0].anki_note_id == Some(123) && !res[1].ok);
    let added = fake.added();
    assert_eq!(added.len(), 1);
    assert!(added[0]["fields"].get("Picture").is_none());
}

#[test]
fn test_find_query_escaping() {
    assert_eq!(
        AnkiConnect::find_query("Polish", "a\"b*c_d:e"),
        "deck:\"Polish\" \"Expression:a\\\"b\\*c\\_d\\:e\""
    );
}

/// Anthropic strict mode 400s on {"type": ["string","null"], "enum": [...]}.
#[test]
fn test_schema_has_no_typelist_enum_with_null() {
    fn walk(n: &Value) {
        match n {
            Value::Object(m) => {
                assert!(
                    !(m.get("type").is_some_and(Value::is_array) && m.contains_key("enum")),
                    "{n}"
                );
                m.values().for_each(walk);
            }
            Value::Array(a) => a.iter().for_each(walk),
            _ => {}
        }
    }
    walk(&card_json_schema()["schema"]);
}
