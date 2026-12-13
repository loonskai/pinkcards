//! The one error type of the service and HTTP layers, and its mapping to FastAPI-shaped responses.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::generator::GenerationError;
use crate::sinks::ankiconnect::AnkiConnectError;
use crate::sinks::apkg::ApkgError;
use crate::store::StoreError;
use crate::tts::TtsError;
use crate::user_settings::SettingError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Python `ValueError`: bad input to a service call. Routes map it to 400 or 409; unmapped it is a 500.
    #[error("{0}")]
    Invalid(String),
    /// `HTTPException(400, detail)`.
    #[error("{0}")]
    BadRequest(String),
    /// `HTTPException(404, detail)`.
    #[error("{0}")]
    NotFound(String),
    /// `HTTPException(409, detail)`.
    #[error("{0}")]
    Conflict(String),
    /// FastAPI request validation failure (422, `detail` is a list of error objects).
    #[error("request validation failed")]
    Validation(Value),
    #[error("{0}")]
    Anki(#[from] AnkiConnectError),
    #[error("{0}")]
    Tts(#[from] TtsError),
    #[error("{0}")]
    Generation(#[from] GenerationError),
    #[error("{0}")]
    Apkg(#[from] ApkgError),
    #[error("{0}")]
    Store(#[from] StoreError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// Anything else (Python: an unhandled exception).
    #[error("{0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<SettingError> for Error {
    fn from(e: SettingError) -> Self {
        Self::Invalid(e.0)
    }
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Self::Store(StoreError::Db(e))
    }
}

impl Error {
    /// Route-level mapping of `ValueError` to `HTTPException(400, str(e))`.
    pub fn bad_request(self) -> Self {
        match self {
            Self::Invalid(m) => Self::BadRequest(m),
            other => other,
        }
    }

    /// Route-level mapping of `ValueError` to `HTTPException(409, str(e))`.
    pub fn conflict(self) -> Self {
        match self {
            Self::Invalid(m) => Self::Conflict(m),
            other => other,
        }
    }

    /// One 422 entry in FastAPI's format.
    pub fn validation(kind: &str, loc: Value, msg: &str, input: Value) -> Self {
        Self::Validation(json!([{"type": kind, "loc": loc, "msg": msg, "input": input}]))
    }

    /// The message a failed job reports (Python `str(e) or type(e).__name__`).
    pub fn job_message(&self) -> String {
        let m = self.to_string();
        if m.is_empty() {
            match self {
                Self::Invalid(_) => "ValueError",
                Self::Anki(_) => "AnkiConnectError",
                Self::Tts(_) => "TTSError",
                Self::Generation(_) => "GenerationError",
                _ => "Exception",
            }
            .into()
        } else {
            m
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, detail) = match self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, Value::from(m)),
            Self::NotFound(m) => (StatusCode::NOT_FOUND, Value::from(m)),
            Self::Conflict(m) => (StatusCode::CONFLICT, Value::from(m)),
            Self::Validation(v) => (StatusCode::UNPROCESSABLE_ENTITY, v),
            other => {
                tracing::error!("unhandled error: {other}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    [("content-type", "text/plain; charset=utf-8")],
                    "Internal Server Error",
                )
                    .into_response();
            }
        };
        (status, axum::Json(json!({ "detail": detail }))).into_response()
    }
}
