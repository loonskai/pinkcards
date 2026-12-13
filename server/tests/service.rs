//! Port of `backend/tests/test_service.py`.
mod common;

use anki_cloze::service::Service;
use common::*;
use serde_json::{Value, json};
use std::sync::Arc;

async fn make(
    tmp: &std::path::Path,
    notes: Vec<anki_cloze::models::SourceNoteIn>,
) -> (Service, Arc<FakeGen>) {
    let s = Arc::new(settings(tmp));
    let st = store(&s).await;
    let g = FakeGen::new();
    (
        Service::new(s, st, sources(notes), g.clone(), None, None),
        g,
    )
}

#[tokio::test]
async fn test_sync_flow_and_dedup() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = note("S:skakać", "skakać", Some("pl"));
    a.instruction = Some("verb".into());
    let notes = vec![
        a,
        note("S:bad", "bad", Some("pl")),
        note("S:xx", "xx", None),
    ];
    let (svc, g) = make(tmp.path(), notes).await;
    let r = svc.sync(&none(), None).await.unwrap();
    assert_eq!(
        (&r["generated"], &r["failed"], &r["unsupported"]),
        (&json!(1), &json!(1), &json!(1))
    );
    let c = svc
        .store
        .list_cards(Some("generated"), None)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(c["deck"], json!("Polish"));
    assert_eq!(c["tags"], json!(["auto", "src::sheets"]));
    assert_eq!(
        c["note"],
        json!("Base form: skakać / skoczyć<br><div class=\"pc-source\">Notes</div>")
    );
    assert_eq!(
        svc.store
            .get_source_note("gsheets:S:xx")
            .await
            .unwrap()
            .unwrap()["status"],
        json!("unsupported")
    );

    // second sync creates nothing new
    let r2 = svc.sync(&none(), None).await.unwrap();
    assert_eq!(r2["generated"], json!(0));
    assert_eq!(count(&svc.store, "SELECT count(*) FROM cards").await, 2);

    // approve, then a new-form child excludes the used form
    let cid = id(&c);
    assert_eq!(
        svc.approve(&[cid], &none(), None).await.unwrap()["approved"],
        json!([cid])
    );
    let child = svc
        .add_child(cid, "new_form", &none(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(child["parent_card_id"], json!(cid));
    assert_eq!(child["kind"], json!("new_form"));
    assert!(
        g.last_call()
            .excluded_forms
            .contains(&"skoczył".to_string())
    );
}

#[tokio::test]
async fn test_unsupported_requeued_when_language_added() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), vec![note("S:xx", "xx", None)]).await;
    svc.sync(&none(), None).await.unwrap();
    let mut s = (*svc.s).clone();
    s.anki.decks.insert("de".into(), "German".into());
    assert_eq!(
        svc.store
            .requeue_unsupported(&s.supported_languages())
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn test_edit_rebuilds_note_and_requires_reapproval() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), vec![note("S:a", "a", Some("pl"))]).await;
    svc.sync(&none(), None).await.unwrap();
    let c = svc.store.list_cards(None, None).await.unwrap().remove(0);
    let cid = id(&c);
    svc.approve(&[cid], &none(), None).await.unwrap();
    let out = svc
        .edit(
            cid,
            &obj(json!({"expression": "dom", "grammar": {"gender": "m"}, "is_base_form": false})),
        )
        .await
        .unwrap();
    assert_eq!(
        out["note"],
        json!("Base form: dom (m.)<br><div class=\"pc-source\">Notes</div>")
    );
    assert_eq!(out["status"], json!("generated"));
    let bad = svc
        .edit(cid, &obj(json!({"text": "no cloze"})))
        .await
        .unwrap();
    assert!(
        bad["validation_errors"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    let refused = &svc.approve(&[cid], &none(), None).await.unwrap()["refused"];
    assert!(
        refused.as_object().is_some_and(|m| !m.is_empty()),
        "{refused}"
    );
}

#[tokio::test]
async fn test_known_word_flagged() {
    let tmp = tempfile::tempdir().unwrap();
    let (svc, _) = make(tmp.path(), vec![note("S:a", "a", Some("pl"))]).await;
    svc.sync(&none(), None).await.unwrap();
    let cid = id(&svc.store.list_cards(None, None).await.unwrap()[0]);
    svc.approve(&[cid], &none(), None).await.unwrap();
    svc.store
        .upsert_source_notes(&[note("S:b", "b", Some("pl"))])
        .await
        .unwrap();
    svc.sync(&none(), None).await.unwrap();
    let known: Vec<Value> = svc
        .store
        .list_cards(Some("generated"), None)
        .await
        .unwrap()
        .iter()
        .map(|c| c["already_known"].clone())
        .collect();
    assert_eq!(known, vec![json!(1)]);
}
