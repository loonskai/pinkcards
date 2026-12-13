//! HTTP API (`api.py`): same paths, methods, status codes and `{"detail": ...}` error bodies as FastAPI.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path as UrlPath, RawQuery, Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use serde_json::{Map, Value, json};
use tower_http::cors::{AllowHeaders, AllowMethods, CorsLayer};
use tower_http::services::ServeFile;

use crate::config::Settings;
use crate::error::{Error, Result};
use crate::generator::openrouter::OpenRouterGenerator;
use crate::generator::validate::validate_card;
use crate::http::ReqwestTransport;
use crate::jobs::{JobFuture, JobRegistry};
use crate::models::card_kind;
use crate::py;
use crate::service::{Hooks, Service, base_name, get_str, regen_ok_status};
use crate::sinks::ankiconnect::AnkiConnect;
use crate::sources::SourceAdapter;
use crate::sources::gsheets::GsheetsSource;
use crate::sources::readwise::ReadwiseSource;
use crate::sources::zotero::ZoteroSource;
use crate::status::collect_status;
use crate::store::{Row_, Store};
use crate::tts::openrouter::OpenRouterTts;
use crate::user_settings::UserSettings;

#[derive(Clone)]
pub struct AppState {
    pub svc: Arc<Service>,
    pub jobs: JobRegistry,
}

impl AppState {
    pub fn new(svc: Service) -> Self {
        Self {
            svc: Arc::new(svc),
            jobs: JobRegistry::new(),
        }
    }
}

/// The production wiring of `api.build_service`.
pub async fn build_service(s: Settings) -> Result<Service> {
    let s = Arc::new(s);
    let store = Arc::new(Store::open(&s.db_path()).await?);
    let t30 = ReqwestTransport::shared(Duration::from_secs(30));
    let t120 = ReqwestTransport::shared(Duration::from_secs(120));
    let sources: Vec<(String, Box<dyn SourceAdapter>)> = vec![
        (
            "readwise".into(),
            Box::new(ReadwiseSource::new(s.clone(), t30.clone())),
        ),
        (
            "zotero".into(),
            Box::new(ZoteroSource::new(s.clone(), t30.clone())),
        ),
        (
            "gsheets".into(),
            Box::new(GsheetsSource::new(s.clone(), t30.clone())),
        ),
    ];
    Ok(Service::new(
        s.clone(),
        store,
        sources,
        Arc::new(OpenRouterGenerator::new(s.clone(), t120.clone())),
        Some(AnkiConnect::new(s.clone(), t30)),
        Some(Arc::new(OpenRouterTts::new(s, t120))),
    ))
}

pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("http://localhost:5173"),
            HeaderValue::from_static("http://127.0.0.1:5173"),
        ])
        .allow_methods(AllowMethods::mirror_request())
        .allow_headers(AllowHeaders::mirror_request());
    Router::new()
        .route("/api/status", get(status))
        .route("/api/settings", get(get_settings).patch(patch_settings))
        .route("/api/settings/{*key}", delete(delete_setting))
        .route("/api/anki/decks", get(anki_decks))
        .route("/api/tts/voices", get(tts_voices))
        .route("/api/tts/sample", post(tts_sample))
        .route("/api/tts/samples/{filename}", get(get_tts_sample))
        .route("/api/jobs", get(list_jobs))
        .route("/api/jobs/{job_id}", get(get_job))
        .route("/api/jobs/{job_id}/cancel", post(cancel_job))
        .route("/api/sync", post(sync))
        .route("/api/cards", get(cards))
        .route("/api/notes/unsupported", get(unsupported))
        .route("/api/cards/approve", post(approve))
        .route("/api/cards/{card_id}", patch(edit))
        .route("/api/cards/{card_id}/reject", post(reject))
        .route("/api/cards/{card_id}/unreject", post(unreject))
        .route("/api/cards/{card_id}/regenerate", post(regenerate))
        .route("/api/cards/{card_id}/language", post(change_language))
        .route(
            "/api/cards/{card_id}/another-meaning",
            post(another_meaning),
        )
        .route("/api/cards/{card_id}/new-form", post(new_form))
        .route("/api/cards/{card_id}/audio", get(card_audio))
        .route(
            "/api/cards/{card_id}/regenerate-audio",
            post(regenerate_audio),
        )
        .route(
            "/api/cards/{card_id}/regenerate-details",
            post(regenerate_details),
        )
        .route("/api/cards/{card_id}/resend-to-anki", post(resend_to_anki))
        .route("/api/push", post(push))
        .route("/api/export", post(export))
        .route("/api/export/confirm", post(confirm_export))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(cors)
        .with_state(state)
}

async fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        axum::Json(json!({"detail": "Not Found"})),
    )
        .into_response()
}

async fn method_not_allowed() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        axum::Json(json!({"detail": "Method Not Allowed"})),
    )
        .into_response()
}

// ---------- request validation (FastAPI/pydantic shapes) ----------

/// Collects 422 entries like FastAPI does (path, then query, then body), reported together.
#[derive(Default)]
struct Errors(Vec<Value>);

impl Errors {
    fn push(&mut self, kind: &str, loc: Value, msg: &str, input: Value) {
        self.0
            .push(json!({"type": kind, "loc": loc, "msg": msg, "input": input}));
    }

    fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Error::Validation(Value::Array(self.0)))
        }
    }
}

fn path_int(errs: &mut Errors, name: &str, raw: &str) -> i64 {
    match raw.trim().parse::<i64>() {
        Ok(n) => n,
        Err(_) => {
            errs.push(
                "int_parsing",
                json!(["path", name]),
                "Input should be a valid integer, unable to parse string as an integer",
                json!(raw),
            );
            0
        }
    }
}

/// Query string pairs (last value wins, as FastAPI does for scalar params).
fn query_param(q: &Option<String>, name: &str) -> Option<String> {
    let q = q.as_deref()?;
    let pairs: Vec<(String, String)> = serde_urlencoded::from_str(q).unwrap_or_default();
    pairs
        .into_iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
}

fn query_bool(errs: &mut Errors, q: &Option<String>, name: &str, default: bool) -> bool {
    let Some(v) = query_param(q, name) else {
        return default;
    };
    match v.to_lowercase().as_str() {
        "1" | "on" | "t" | "true" | "y" | "yes" => true,
        "0" | "off" | "f" | "false" | "n" | "no" => false,
        _ => {
            errs.push(
                "bool_parsing",
                json!(["query", name]),
                "Input should be a valid boolean, unable to interpret input",
                json!(v),
            );
            default
        }
    }
}

/// Parsed JSON body; `None` for an empty body. Invalid JSON is a 422 `json_invalid`.
fn json_body(errs: &mut Errors, body: &Bytes) -> Option<Value> {
    if body.is_empty() {
        return None;
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(v) => Some(v),
        Err(e) => {
            let pos = byte_offset(body, e.line(), e.column());
            errs.0.push(json!({
                "type": "json_invalid", "loc": ["body", pos], "msg": "JSON decode error", "input": {},
                "ctx": {"error": e.to_string()},
            }));
            None
        }
    }
}

fn byte_offset(body: &[u8], line: usize, column: usize) -> usize {
    let mut off = 0;
    for (i, l) in body.split(|b| *b == b'\n').enumerate() {
        if i + 1 == line {
            return off + column.saturating_sub(1);
        }
        off += l.len() + 1;
    }
    off
}

/// `fields: dict = Body(...)`.
fn body_dict(errs: &mut Errors, body: &Bytes) -> Map<String, Value> {
    let had = errs.0.len();
    match json_body(errs, body) {
        Some(Value::Object(m)) => m,
        Some(other) => {
            errs.push(
                "dict_type",
                json!(["body"]),
                "Input should be a valid dictionary",
                other,
            );
            Map::new()
        }
        None => {
            if errs.0.len() == had {
                errs.push("missing", json!(["body"]), "Field required", Value::Null);
            }
            Map::new()
        }
    }
}

/// `name: ... = Body(..., embed=True)`: the field's value (`None` = absent). A non-object body means
/// the field is missing, even for an optional field (FastAPI behaviour).
fn embedded(errs: &mut Errors, body: &Bytes, name: &str, required: bool) -> Option<Value> {
    let had = errs.0.len();
    let v = match json_body(errs, body) {
        Some(Value::Object(mut m)) => m.remove(name),
        Some(_) => {
            errs.push(
                "missing",
                json!(["body", name]),
                "Field required",
                Value::Null,
            );
            return None;
        }
        None => None,
    };
    if v.is_none() && required && errs.0.len() == had {
        errs.push(
            "missing",
            json!(["body", name]),
            "Field required",
            Value::Null,
        );
    }
    v
}

fn lax_int(errs: &mut Errors, loc: Value, v: &Value) -> i64 {
    let fail = |errs: &mut Errors, kind: &str, msg: &str| {
        errs.push(kind, loc.clone(), msg, v.clone());
        0
    };
    match v {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i
            } else {
                match n.as_f64() {
                    Some(f) if f.fract() == 0.0 && f.is_finite() => f as i64,
                    _ => fail(
                        errs,
                        "int_from_float",
                        "Input should be a valid integer, got a number with a fractional part",
                    ),
                }
            }
        }
        Value::Bool(b) => i64::from(*b),
        Value::String(s) => match s.trim().parse::<i64>() {
            Ok(i) => i,
            Err(_) => fail(
                errs,
                "int_parsing",
                "Input should be a valid integer, unable to parse string as an integer",
            ),
        },
        _ => fail(errs, "int_type", "Input should be a valid integer"),
    }
}

/// `str` (or `str | None` when `optional`) body field value.
fn str_field(errs: &mut Errors, name: &str, v: Option<Value>, optional: bool) -> Option<String> {
    match v {
        None => None,
        Some(Value::Null) if optional => None,
        Some(Value::String(s)) => Some(s),
        Some(other) => {
            errs.push(
                "string_type",
                json!(["body", name]),
                "Input should be a valid string",
                other,
            );
            None
        }
    }
}

// ---------- helpers ----------

/// `_card()`: add the derived fields the UI reads.
fn card_view(svc: &Service, us: &UserSettings, mut c: Row_) -> Value {
    let errs: Vec<String> = if c.get("text").is_some_and(py::truthy) {
        validate_card(&c)
    } else {
        vec!["no content".into()]
    };
    let lang = get_str(&c, "language").map(str::to_string);
    let lang = lang.as_deref();
    c.insert("validation_errors".into(), json!(errs));
    c.insert("details_enabled".into(), json!(us.details_enabled(lang)));
    let stale = c.get("details_stale").is_some_and(py::truthy);
    c.insert("details_stale".into(), json!(stale));
    c.insert("audio_enabled".into(), json!(us.tts_enabled(lang)));
    let id = c.get("id").cloned().unwrap_or(Value::Null);
    let url = match get_str(&c, "audio_file") {
        Some(f) if !f.is_empty() && svc.audio_path(f).is_file() => {
            json!(format!("/api/cards/{id}/audio"))
        }
        _ => Value::Null,
    };
    c.insert("audio_url".into(), url);
    let flagged = c.get("already_known").is_some_and(py::truthy)
        || get_str(&c, "language_confidence") == Some("low");
    c.insert("flagged".into(), json!(flagged));
    Value::Object(c)
}

async fn card_out(svc: &Service, c: Row_) -> Result<Value> {
    let us = svc.us().await?;
    Ok(card_view(svc, &us, c))
}

async fn need_card(svc: &Service, id: i64) -> Result<Row_> {
    svc.store
        .get_card(id)
        .await?
        .ok_or_else(|| Error::NotFound("card not found".into()))
}

fn accepted(job: Value) -> Response {
    (
        StatusCode::ACCEPTED,
        axum::Json(json!({"job_id": job["id"]})),
    )
        .into_response()
}

fn ok_json(v: Value) -> Response {
    axum::Json(v).into_response()
}

/// Start a job running `f(svc, hooks)`; 202 `{job_id}` or 409 on conflict.
fn start_job<F, Fut>(
    st: &AppState,
    kind: &str,
    card_id: Option<i64>,
    phase: &str,
    f: F,
) -> Result<Response>
where
    F: FnOnce(Arc<Service>, Hooks) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<Value>> + Send + 'static,
{
    let svc = st.svc.clone();
    let job = st
        .jobs
        .start(kind, card_id, None, phase, move |h| -> JobFuture {
            Box::pin(f(svc, h))
        })?;
    Ok(accepted(job))
}

async fn file_response(path: &Path, req: Request) -> Response {
    // .mp3 → audio/mpeg (FileResponse media_type); supports Range requests for audio seeking
    match ServeFile::new(path).try_call(req).await {
        Ok(r) => r.map(Body::new).into_response(),
        Err(e) => Error::Io(e).into_response(),
    }
}

// ---------- routes ----------

async fn status(State(st): State<AppState>) -> Result<Response> {
    Ok(ok_json(collect_status(&st.svc).await?))
}

async fn get_settings(State(st): State<AppState>) -> Result<Response> {
    Ok(ok_json(st.svc.us().await?.dump()))
}

async fn patch_settings(State(st): State<AppState>, body: Bytes) -> Result<Response> {
    let mut errs = Errors::default();
    let patch = body_dict(&mut errs, &body);
    errs.finish()?;
    let r = st
        .svc
        .update_settings(&Value::Object(patch))
        .await
        .map_err(Error::bad_request)?;
    Ok(ok_json(r))
}

async fn delete_setting(
    State(st): State<AppState>,
    UrlPath(key): UrlPath<String>,
) -> Result<Response> {
    let r = st
        .svc
        .reset_setting(&key)
        .await
        .map_err(Error::bad_request)?;
    Ok(ok_json(r))
}

async fn anki_decks(State(st): State<AppState>) -> Result<Response> {
    let Some(anki) = &st.svc.anki else {
        return Ok(ok_json(
            json!({"available": false, "decks": [], "reason": "AnkiConnect not configured"}),
        ));
    };
    Ok(ok_json(match anki.deck_names().await {
        Ok(d) => json!({"available": true, "decks": d, "reason": null}),
        Err(e) => json!({"available": false, "decks": [], "reason": e.0}),
    }))
}

async fn tts_voices(State(st): State<AppState>, RawQuery(q): RawQuery) -> Result<Response> {
    let model = query_param(&q, "model");
    let us = st.svc.us().await?;
    let not_configured = || {
        json!({"available": false, "model": model.clone().unwrap_or_default(), "voices": [],
               "reason": "TTS client not configured"})
    };
    let Some(tts) = &st.svc.tts else {
        return Ok(ok_json(not_configured()));
    };
    Ok(ok_json(
        match tts.voices_for_model(model.as_deref(), &us).await {
            None => not_configured(),
            Some(Ok(res)) => {
                let mut out = Map::new();
                out.insert("available".into(), json!(true));
                if let Value::Object(m) = res {
                    out.extend(m);
                }
                out.insert("reason".into(), Value::Null);
                Value::Object(out)
            }
            Some(Err(e)) => {
                let m = model
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| us.tts_model());
                json!({"available": false, "model": m, "voices": [], "reason": e})
            }
        },
    ))
}

async fn tts_sample(State(st): State<AppState>, body: Bytes) -> Result<Response> {
    let mut errs = Errors::default();
    let b = body_dict(&mut errs, &body);
    errs.finish()?;
    let snap = st.svc.us().await?;
    let language = b.get("language").filter(|v| py::truthy(v)).cloned();
    let Some(language) = language else {
        return Err(Error::BadRequest("language is required".into()));
    };
    let lang_s = py::str_of(&language);
    let voice = b.get("voice").filter(|v| !v.is_null()).map(py::str_of);
    let instruction = b
        .get("instruction")
        .filter(|v| !v.is_null())
        .map(py::str_of);
    let v = py::strip(
        &voice
            .clone()
            .unwrap_or_else(|| snap.tts_voice(Some(&lang_s))),
    )
    .to_string();
    if snap.tts_model().is_empty() || v.is_empty() {
        return Err(Error::Conflict(format!(
            "TTS model and voice must be configured for {}",
            py::repr_value(&language)
        )));
    }
    start_job(
        &st,
        "tts_sample",
        None,
        "Generating sample",
        move |svc, h| async move {
            let r = svc
                .generate_tts_sample(
                    &lang_s,
                    voice.as_deref(),
                    instruction.as_deref(),
                    &h,
                    Some(snap),
                )
                .await?;
            Ok(r.unwrap_or(Value::Null))
        },
    )
}

async fn get_tts_sample(
    State(st): State<AppState>,
    UrlPath(filename): UrlPath<String>,
    req: Request,
) -> Result<Response> {
    let path = st
        .svc
        .s
        .audio_dir()
        .join("_samples")
        .join(base_name(&filename));
    if !path.is_file() {
        return Err(Error::NotFound("sample not found".into()));
    }
    Ok(file_response(&path, req).await)
}

async fn list_jobs(State(st): State<AppState>, RawQuery(q): RawQuery) -> Result<Response> {
    let mut errs = Errors::default();
    let active = query_bool(&mut errs, &q, "active", true);
    errs.finish()?;
    Ok(ok_json(if active {
        json!(st.jobs.list_active())
    } else {
        json!([])
    }))
}

async fn get_job(State(st): State<AppState>, UrlPath(id): UrlPath<String>) -> Result<Response> {
    st.jobs
        .get(&id)
        .map(ok_json)
        .ok_or_else(|| Error::NotFound("job not found".into()))
}

async fn cancel_job(State(st): State<AppState>, UrlPath(id): UrlPath<String>) -> Result<Response> {
    Ok(ok_json(st.jobs.cancel(&id)?))
}

async fn sync(State(st): State<AppState>) -> Result<Response> {
    let s = collect_status(&st.svc).await?;
    if s["sync"]["enabled"] != json!(true) {
        return Err(Error::Conflict(py::str_of(&s["sync"]["reason"])));
    }
    let snap = st.svc.us().await?;
    start_job(
        &st,
        "sync",
        None,
        "Fetching sources",
        move |svc, h| async move { svc.sync(&h, Some(snap)).await },
    )
}

async fn cards(State(st): State<AppState>, RawQuery(q): RawQuery) -> Result<Response> {
    let mut errs = Errors::default();
    let flagged = query_bool(&mut errs, &q, "flagged", false);
    errs.finish()?;
    let status = query_param(&q, "status");
    let language = query_param(&q, "language");
    let us = st.svc.us().await?;
    let mut items: Vec<Value> = st
        .svc
        .store
        .list_cards(status.as_deref(), language.as_deref())
        .await?
        .into_iter()
        .map(|c| card_view(&st.svc, &us, c))
        .collect();
    if flagged {
        items.retain(|c| c["flagged"] == json!(true));
    }
    Ok(ok_json(json!(items)))
}

async fn unsupported(State(st): State<AppState>) -> Result<Response> {
    Ok(ok_json(json!(
        st.svc.store.list_notes("unsupported").await?
    )))
}

async fn edit(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
    body: Bytes,
) -> Result<Response> {
    let mut errs = Errors::default();
    let id = path_int(&mut errs, "card_id", &card_id);
    let fields = body_dict(&mut errs, &body);
    errs.finish()?;
    need_card(&st.svc, id).await?;
    let c = st.svc.edit(id, &fields).await?;
    Ok(ok_json(card_out(&st.svc, c).await?))
}

async fn approve(State(st): State<AppState>, body: Bytes) -> Result<Response> {
    let mut errs = Errors::default();
    let ids_v = embedded(&mut errs, &body, "ids", true);
    let mut ids = Vec::new();
    match ids_v {
        Some(Value::Array(items)) => {
            for (i, v) in items.iter().enumerate() {
                ids.push(lax_int(&mut errs, json!(["body", "ids", i]), v));
            }
        }
        Some(other) => errs.push(
            "list_type",
            json!(["body", "ids"]),
            "Input should be a valid list",
            other,
        ),
        None => {}
    }
    errs.finish()?;
    let snap = st.svc.us().await?;
    start_job(
        &st,
        "approve",
        None,
        "Approving",
        move |svc, h| async move { svc.approve(&ids, &h, Some(snap)).await },
    )
}

/// Path id parsed + card must exist.
async fn card_param(st: &AppState, raw: &str) -> Result<(i64, Row_)> {
    let mut errs = Errors::default();
    let id = path_int(&mut errs, "card_id", raw);
    errs.finish()?;
    Ok((id, need_card(&st.svc, id).await?))
}

async fn reject(State(st): State<AppState>, UrlPath(card_id): UrlPath<String>) -> Result<Response> {
    let (id, _) = card_param(&st, &card_id).await?;
    st.svc.reject(id).await?;
    Ok(ok_json(json!({"ok": true})))
}

async fn unreject(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    let (id, _) = card_param(&st, &card_id).await?;
    st.svc.unreject(id).await?;
    Ok(ok_json(json!({"ok": true})))
}

async fn opt_card(svc: &Service, c: Option<Row_>) -> Result<Value> {
    match c {
        Some(c) => card_out(svc, c).await,
        None => Ok(Value::Null),
    }
}

async fn regenerate(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
    body: Bytes,
) -> Result<Response> {
    let mut errs = Errors::default();
    let id = path_int(&mut errs, "card_id", &card_id);
    let v = embedded(&mut errs, &body, "instruction", false);
    let instruction = str_field(&mut errs, "instruction", v, true);
    errs.finish()?;
    need_card(&st.svc, id).await?;
    let snap = st.svc.us().await?;
    start_job(
        &st,
        "regenerate",
        Some(id),
        "Regenerating",
        move |svc, h| async move {
            let c = svc
                .regenerate(id, instruction.as_deref(), None, &h, Some(snap))
                .await?;
            opt_card(&svc, c).await
        },
    )
}

async fn change_language(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
    body: Bytes,
) -> Result<Response> {
    let mut errs = Errors::default();
    let id = path_int(&mut errs, "card_id", &card_id);
    let v = embedded(&mut errs, &body, "language", true);
    let language = str_field(&mut errs, "language", v, false);
    errs.finish()?;
    let language = language.unwrap_or_default();
    need_card(&st.svc, id).await?;
    let snap = st.svc.us().await?;
    start_job(
        &st,
        "change_language",
        Some(id),
        "Changing language",
        move |svc, h| async move {
            let c = svc.change_language(id, &language, &h, Some(snap)).await?;
            opt_card(&svc, c).await
        },
    )
}

async fn child(
    st: AppState,
    card_id: &str,
    job_kind: &str,
    kind: &'static str,
    phase: &str,
) -> Result<Response> {
    let (id, _) = card_param(&st, card_id).await?;
    let snap = st.svc.us().await?;
    start_job(&st, job_kind, Some(id), phase, move |svc, h| async move {
        let c = svc.add_child(id, kind, &h, Some(snap)).await?;
        opt_card(&svc, c).await
    })
}

async fn another_meaning(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    child(
        st,
        &card_id,
        "another_meaning",
        card_kind::ANOTHER_MEANING,
        "Generating meaning",
    )
    .await
}

async fn new_form(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    child(
        st,
        &card_id,
        "new_form",
        card_kind::NEW_FORM,
        "Generating form",
    )
    .await
}

async fn card_audio(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
    req: Request,
) -> Result<Response> {
    let (_, c) = card_param(&st, &card_id).await?;
    let path = match get_str(&c, "audio_file") {
        Some(f) if !f.is_empty() && st.svc.audio_path(f).is_file() => st.svc.audio_path(f),
        _ => return Err(Error::NotFound("no audio".into())),
    };
    Ok(file_response(&path, req).await)
}

fn with_extra(card: Value, extra: &[(&str, Value)]) -> Value {
    let mut m = match card {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    for (k, v) in extra {
        m.insert((*k).to_string(), v.clone());
    }
    Value::Object(m)
}

async fn regenerate_audio(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    let (id, c) = card_param(&st, &card_id).await?;
    let snap = st.svc.us().await?;
    if !regen_ok_status(&c, false) {
        return Err(Error::Conflict(
            "audio can only be regenerated for approved, failed, exported or sent cards".into(),
        ));
    }
    let lang = get_str(&c, "language");
    if !snap.tts_enabled(lang) {
        return Err(Error::Conflict(format!(
            "audio is not enabled for language {}",
            py::repr_opt(lang)
        )));
    }
    start_job(
        &st,
        "regenerate_audio",
        Some(id),
        "Generating audio",
        move |svc, h| async move {
            match svc.regenerate_audio(id, &h, Some(snap)).await? {
                Some(r) => Ok(with_extra(
                    card_out(&svc, r.card).await?,
                    &[("anki", r.anki)],
                )),
                None => Ok(Value::Null),
            }
        },
    )
}

async fn regenerate_details(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    let (id, c) = card_param(&st, &card_id).await?;
    let snap = st.svc.us().await?;
    if !regen_ok_status(&c, true) {
        return Err(Error::Conflict(
            "notes can only be regenerated for generated, approved, failed, exported or sent cards"
                .into(),
        ));
    }
    let lang = get_str(&c, "language");
    if !snap.details_enabled(lang) {
        return Err(Error::Conflict(format!(
            "details are not enabled for language {}",
            py::repr_opt(lang)
        )));
    }
    start_job(
        &st,
        "regenerate_details",
        Some(id),
        "Regenerating notes",
        move |svc, h| async move {
            match svc.regenerate_details(id, &h, Some(snap)).await? {
                Some(r) => {
                    let err = r.error.map_or(Value::Null, Value::from);
                    Ok(with_extra(
                        card_out(&svc, r.card).await?,
                        &[("anki", r.anki), ("details_error", err)],
                    ))
                }
                None => Ok(Value::Null),
            }
        },
    )
}

async fn resend_to_anki(
    State(st): State<AppState>,
    UrlPath(card_id): UrlPath<String>,
) -> Result<Response> {
    let (id, _) = card_param(&st, &card_id).await?;
    let r = st.svc.resend_to_anki(id).await.map_err(Error::conflict)?;
    Ok(ok_json(with_extra(
        card_out(&st.svc, r.card).await?,
        &[("anki", r.anki)],
    )))
}

async fn push(State(st): State<AppState>) -> Result<Response> {
    let Some(anki) = &st.svc.anki else {
        return Err(Error::Conflict("AnkiConnect not configured".into()));
    };
    let snap = st.svc.us().await?;
    let problems = anki.check(&snap).await;
    if !problems.is_empty() {
        return Err(Error::Conflict(problems.join("; ")));
    }
    start_job(
        &st,
        "push",
        None,
        "Checking Anki",
        move |svc, h| async move {
            // Push cannot be cancelled: hooks carry progress only
            let h = Hooks {
                progress: h.progress,
                cancelled: None,
            };
            svc.push(&h, Some(snap)).await
        },
    )
}

async fn export(State(st): State<AppState>) -> Result<Response> {
    if st.svc.anki.is_none() {
        return Err(Error::Conflict("templates need AnkiConnect once".into()));
    }
    let snap = st.svc.us().await?;
    start_job(
        &st,
        "export",
        None,
        "Reading Anki templates",
        move |svc, h| async move {
            let h = Hooks {
                progress: h.progress,
                cancelled: None,
            };
            svc.export_apkg(&h, Some(snap)).await
        },
    )
}

async fn confirm_export(State(st): State<AppState>) -> Result<Response> {
    Ok(ok_json(
        json!({"confirmed": st.svc.confirm_exported().await?}),
    ))
}
