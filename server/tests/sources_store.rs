//! Port of `backend/tests/test_sources_store.py` (the Readwise, Zotero and Sheets tests live as unit
//! tests next to their adapters in `src/sources/`).
mod common;

use anki_cloze::models::SourceNoteIn;
use anki_cloze::store::backup::{make_backup, restore_backup};
use common::*;
use serde_json::json;
use std::sync::Arc;

#[tokio::test]
async fn test_sheet_words_jump_the_queue() {
    let tmp = tempfile::tempdir().unwrap();
    let st = store(&settings(tmp.path())).await;
    let rw: Vec<_> = (0..3)
        .map(|i| SourceNoteIn::new("readwise", &i.to_string(), "w"))
        .collect();
    st.upsert_source_notes(&rw).await.unwrap();
    let mut n = SourceNoteIn::new("gsheets", "S:a", "a");
    n.language_hint = Some("fr".into());
    st.upsert_source_notes(&[n]).await.unwrap();
    assert_eq!(
        st.pending_notes(2).await.unwrap()[0]["id"],
        json!("gsheets:S:a")
    );
}

#[tokio::test]
async fn test_upsert_idempotent_and_status_preserved() {
    let tmp = tempfile::tempdir().unwrap();
    let st = store(&settings(tmp.path())).await;
    let mut n = SourceNoteIn::new("gsheets", "S:dom", "dom");
    n.language_hint = Some("pl".into());
    assert_eq!(
        st.upsert_source_notes(std::slice::from_ref(&n))
            .await
            .unwrap(),
        1
    );
    st.set_note_status(&n.id(), "rejected", None).await.unwrap();
    let mut n2 = n.clone();
    n2.instruction = Some("changed comment".into());
    assert_eq!(st.upsert_source_notes(&[n2]).await.unwrap(), 0);
    let row = st.get_source_note(&n.id()).await.unwrap().unwrap();
    assert_eq!(row["status"], json!("rejected"));
    assert_eq!(row["instruction"], json!("changed comment"));
    assert_eq!(count(&st, "SELECT count(*) FROM source_notes").await, 1);
}

#[tokio::test]
async fn test_backup_restore_roundtrip_and_rotation() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Arc::new(settings(tmp.path()));
    let st = store(&s).await;
    st.upsert_source_notes(&[SourceNoteIn::new("gsheets", "S:a", "a")])
        .await
        .unwrap();
    let mut files = vec![];
    for _ in 0..5 {
        files.push(
            make_backup(&s.db_path(), &s.backup_dir(), 3, "manual")
                .await
                .unwrap(),
        );
    }
    let n_db = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(n_db(&s.backup_dir()).len(), 3);
    st.execute("DELETE FROM source_notes", &[]).await.unwrap();
    drop(st);
    restore_backup(&s.db_path(), &s.backup_dir(), files.last().unwrap(), 10)
        .await
        .unwrap();
    let st = store(&s).await;
    assert_eq!(count(&st, "SELECT count(*) FROM source_notes").await, 1);
    assert!(
        n_db(&s.backup_dir())
            .iter()
            .any(|f| f.contains("pre-restore"))
    );
}
