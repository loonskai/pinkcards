//! `anki-cloze` command line (`cli.py` minus Reverso, plus `serve`).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};
use serde_json::Value;

use crate::api::{AppState, build_service, router};
use crate::config::{Settings, load_settings};
use crate::http::ReqwestTransport;
use crate::py;
use crate::sources::SourceAdapter;
use crate::sources::gsheets::GsheetsSource;
use crate::sources::readwise::ReadwiseSource;
use crate::sources::zotero::ZoteroSource;
use crate::store::backup::{make_backup, restore_backup};
use crate::tts::base::sample;
use crate::tts::openrouter::OpenRouterTts;
use crate::tts::{SpeechRequest, Tts};
use crate::user_settings::UserSettings;

#[derive(Parser)]
#[command(name = "anki-cloze")]
pub struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the HTTP API (the UI's Vite dev server proxies /api to it)
    Serve {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 8000)]
        port: u16,
    },
    /// Print raw JSON from a source, unfiltered
    Inspect {
        source: InspectSource,
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// tts: comma-separated voices to sample for each enabled language (default: the configured voice)
        #[arg(long)]
        voices: Option<String>,
        /// Write output to this file (sanitize before committing!)
        #[arg(long)]
        save: Option<PathBuf>,
    },
    /// Back up the DB now
    Backup,
    /// Restore the DB from a backup file
    Restore { file: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
enum InspectSource {
    Readwise,
    Zotero,
    Sheets,
    Tts,
}

/// Exit code.
pub async fn run(cli: Cli) -> i32 {
    let s = match load_settings(None) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let r = match cli.cmd {
        Cmd::Serve { host, port } => serve(s, &host, port).await,
        Cmd::Inspect {
            source: InspectSource::Tts,
            voices,
            ..
        } => {
            let voices = voices.map(|v| v.split(',').map(str::to_string).collect());
            return inspect_tts(Arc::new(s), voices).await;
        }
        Cmd::Inspect {
            source,
            limit,
            save,
            ..
        } => inspect_source(Arc::new(s), source, limit, save.as_deref()).await,
        Cmd::Backup => make_backup(&s.db_path(), &s.backup_dir(), s.store.backup_keep, "manual")
            .await
            .map(|p| println!("{}", p.display()))
            .map_err(|e| e.to_string()),
        Cmd::Restore { file } => {
            restore_backup(&s.db_path(), &s.backup_dir(), &file, s.store.backup_keep)
                .await
                .map(|pre| {
                    let pre = pre.map_or_else(|| "None".to_string(), |p| p.display().to_string());
                    println!("restored; previous DB saved at {pre}");
                })
                .map_err(|e| e.to_string())
        }
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

async fn serve(s: Settings, host: &str, port: u16) -> Result<(), String> {
    let svc = build_service(s).await.map_err(|e| e.to_string())?;
    let app = router(AppState::new(svc));
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| format!("bad address {host}:{port}: {e}"))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    tracing::info!("anki-cloze API on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|e| e.to_string())
}

async fn inspect_source(
    s: Arc<Settings>,
    source: InspectSource,
    limit: usize,
    save: Option<&Path>,
) -> Result<(), String> {
    let t = ReqwestTransport::shared(Duration::from_secs(30));
    let src: Box<dyn SourceAdapter> = match source {
        InspectSource::Readwise => Box::new(ReadwiseSource::new(s, t)),
        InspectSource::Zotero => Box::new(ZoteroSource::new(s, t)),
        InspectSource::Sheets | InspectSource::Tts => Box::new(GsheetsSource::new(s, t)),
    };
    let items = src.inspect(limit).await.map_err(|e| e.0)?;
    let out = serde_json::to_string_pretty(&Value::Array(items)).map_err(|e| e.to_string())?;
    if let Some(p) = save {
        std::fs::write(p, &out).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    println!("{out}");
    Ok(())
}

/// Python `f"{x:g}"`.
fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let exp = x.abs().log10().floor() as i32;
    if !(-4..6).contains(&exp) {
        let s = format!("{x:.5e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        let e: i32 = e.parse().unwrap_or(0);
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let decimals = (5 - exp).max(0) as usize;
    let s = format!("{x:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn price(pr: &Value, k: &str) -> String {
    let v = match pr.get(k) {
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    };
    format!("${}/1M", fmt_g(v * 1e6))
}

/// Step 1: list speech models + voices. Step 2: check the output format. Then write samples per language.
async fn inspect_tts(s: Arc<Settings>, voices: Option<Vec<String>>) -> i32 {
    if s.openrouter_api_key.is_empty() {
        println!("OPENROUTER_API_KEY not set (.env)");
        return 1;
    }
    let tts = OpenRouterTts::new(
        s.clone(),
        ReqwestTransport::shared(Duration::from_secs(120)),
    );
    let us = UserSettings::defaults(s.clone());
    let models = match tts.speech_models().await {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    println!("{} OpenRouter speech models. Google ones:", models.len());
    let s_of = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    for m in &models {
        if s_of(m, "id").starts_with("google/") {
            let pr = m.get("pricing").cloned().unwrap_or(Value::Null);
            let name = m.get("name").map_or_else(|| "None".to_string(), py::str_of);
            println!(
                "\n  {}  ({name})  input {}, output {}",
                s_of(m, "id"),
                price(&pr, "prompt"),
                price(&pr, "completion")
            );
            let vs: Vec<String> = m
                .get("supported_voices")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(py::str_of).collect())
                .unwrap_or_default();
            println!("    voices: {}", vs.join(", "));
        }
    }
    let model = s.tts.model.clone();
    let cur = models.iter().any(|m| s_of(m, "id") == model);
    let warn = if cur || model.is_empty() {
        ""
    } else {
        "  <-- NOT a speech model"
    };
    println!("\nconfigured: tts.model={}{warn}", py::repr(&model));
    let langs: Vec<String> = s
        .tts
        .languages
        .keys()
        .filter(|l| s.tts_enabled(Some(l)))
        .cloned()
        .collect();
    let Some(first) = langs.first() else {
        println!(
            "no language has audio enabled (needs tts.model + tts.languages.<lang>.enabled + voice)"
        );
        return 1;
    };
    let voice = us.tts_voice(Some(first));
    println!("\nformat check with {model} / {voice}:");
    for fmt in ["mp3", "wav", "pcm"] {
        let text = sample(first).unwrap_or("Bonjour.");
        match tts.synthesize_raw(text, &voice, fmt, &model, "").await {
            Ok(r) => println!(
                "  {fmt}: HTTP {}, content-type {}, {} bytes",
                r.status,
                r.header("content-type").unwrap_or("None"),
                r.body.len()
            ),
            Err(e) => println!("  {fmt}: {}", e.0.split(" (model").next().unwrap_or("")),
        }
    }
    let out = s.audio_dir().join("_samples");
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("{}: {e}", out.display());
        return 1;
    }
    println!("\nsamples -> {}", out.display());
    for lang in &langs {
        let vs = voices
            .clone()
            .unwrap_or_else(|| vec![us.tts_voice(Some(lang))]);
        for v in vs {
            let req = SpeechRequest {
                text: sample(lang).or_else(|| sample("en")).unwrap_or("").into(),
                language: lang.clone(),
                voice: Some(v.clone()),
                instruction: Some(us.tts_voice_instruction(Some(lang))),
                model: None,
            };
            let mp3 = match tts.synthesize(&req, &us).await {
                Ok(b) => b,
                Err(e) => {
                    println!("  {lang}/{v}: FAILED {}", e.0);
                    continue;
                }
            };
            let path = out.join(format!("{lang}_{}_{v}.mp3", model.replace('/', "_")));
            if let Err(e) = std::fs::write(&path, &mp3) {
                println!("  {lang}/{v}: FAILED {e}");
                continue;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            println!("  {name}  ({} bytes)", mp3.len());
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::fmt_g;

    #[test]
    fn fmt_g_matches_python() {
        assert_eq!(fmt_g(0.0), "0");
        assert_eq!(fmt_g(10.0), "10");
        assert_eq!(fmt_g(0.5), "0.5");
        assert_eq!(fmt_g(12.5), "12.5");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(0.00001), "1e-05");
    }
}
