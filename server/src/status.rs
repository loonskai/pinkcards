//! Health roll-up shown as status pills; gates Sync and Push (`status.py`).

use serde_json::{Map, Value, json};

use crate::error::Result;
use crate::service::Service;

fn check(label: &str, ok: bool, msg: String) -> Value {
    json!({"label": label, "ok": ok, "message": msg, "action": null})
}

pub async fn collect_status(svc: &Service) -> Result<Value> {
    let us = svc.us().await?;
    let mut checks = Map::new();
    let mut sources_up = false;
    for (k, src) in &svc.sources {
        let label = match k.as_str() {
            "readwise" => "Readwise",
            "zotero" => "Zotero",
            "gsheets" => "Google",
            other => other,
        };
        let (ok, msg) = src.health().await;
        sources_up |= ok;
        checks.insert(k.clone(), check(label, ok, msg));
    }
    let (anki_ok, anki_msg) = match &svc.anki {
        Some(a) => a.health(&us).await,
        None => (false, "not configured".to_string()),
    };
    checks.insert(
        "anki".into(),
        check("AnkiConnect", anki_ok, anki_msg.clone()),
    );
    let (gen_ok, gen_msg) = svc.generator.health().await;
    let (mut ok, mut msg) = (gen_ok, gen_msg);
    // TTS shares the OpenRouter pill (no separate indicator) but never blocks Sync
    if ok && let Some(tts) = &svc.tts {
        (ok, msg) = tts.health(&us).await;
    }
    checks.insert("openrouter".into(), check("OpenRouter", ok, msg));
    let sync_ok = gen_ok && sources_up;
    let sync_reason = if sync_ok {
        Value::Null
    } else if !gen_ok {
        json!("OpenRouter down")
    } else {
        json!("no source reachable")
    };
    Ok(json!({
        "checks": checks,
        "sync": {"enabled": sync_ok, "reason": sync_reason},
        "push": {"enabled": anki_ok, "reason": if anki_ok { Value::Null } else { json!(anki_msg) }},
    }))
}
