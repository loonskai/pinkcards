//! Google Sheets via a service account: sign a JWT, exchange it for an access token, call `values.get`.
//! Column A = expression, column B = optional comment; one sheet per language.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use super::{FetchResult, SourceAdapter, SourceError, py_str};
use crate::config::Settings;
use crate::dedup::normalize;
use crate::http::{HttpRequest, SharedTransport};
use crate::models::SourceNoteIn;
use crate::py;

pub const SCOPES: &str = "https://www.googleapis.com/auth/spreadsheets.readonly";
const TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
const SHEETS_BASE: &str = "https://sheets.googleapis.com/v4/spreadsheets";

/// Row 1 is skipped only if column A looks like a header, so a word typed into A1 isn't silently dropped.
const HEADER_NAMES: &[&str] = &[
    "expression",
    "expressions",
    "word",
    "words",
    "phrase",
    "słowo",
    "mot",
    "term",
    "vocabulary",
];

fn is_header(row: &[String]) -> bool {
    row.first()
        .is_some_and(|a| HEADER_NAMES.contains(&py::lower(py::strip(a)).as_str()))
}

pub fn rows_to_notes(
    rows: &[Vec<String>],
    spreadsheet_id: &str,
    language: &str,
) -> Vec<SourceNoteIn> {
    let mut seen = std::collections::HashSet::new();
    let mut notes = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if i == 0 && is_header(row) {
            continue;
        }
        let expr = py::strip(row.first().map(String::as_str).unwrap_or("")).to_string();
        if expr.is_empty() {
            continue;
        }
        let comment = row
            .get(1)
            .map(|c| py::strip(c).to_string())
            .filter(|c| !c.is_empty());
        let sid = format!("{spreadsheet_id}:{}", normalize(&expr));
        if !seen.insert(sid.clone()) {
            continue; // duplicate row for the same word: first wins
        }
        let mut n = SourceNoteIn::new("gsheets", &sid, &expr);
        n.instruction = comment;
        n.language_hint = Some(language.to_string());
        n.raw = json!({"row": row, "spreadsheet_id": spreadsheet_id});
        notes.push(n);
    }
    notes
}

pub struct GsheetsSource {
    s: Arc<Settings>,
    transport: SharedTransport,
    /// Fixed access token (tests); `None` = sign a JWT with the service-account key.
    static_token: Option<String>,
    token: Mutex<Option<(Instant, String)>>,
    sheets_base: String,
}

#[derive(serde::Serialize)]
struct Claims<'a> {
    iss: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: i64,
    exp: i64,
}

impl GsheetsSource {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        Self {
            s,
            transport,
            static_token: None,
            token: Mutex::new(None),
            sheets_base: SHEETS_BASE.into(),
        }
    }

    /// Tests: skip the JWT exchange.
    pub fn with_static_token(mut self, token: &str) -> Self {
        self.static_token = Some(token.into());
        self
    }

    pub fn key_path(&self) -> PathBuf {
        self.s.path(&self.s.gsheets.service_account_file)
    }

    pub fn client_email(&self) -> String {
        std::fs::read_to_string(self.key_path())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("client_email").map(py_str))
            .unwrap_or_else(|| "<service account email>".into())
    }

    async fn access_token(&self) -> Result<String, SourceError> {
        if let Some(t) = &self.static_token {
            return Ok(t.clone());
        }
        let mut cached = self.token.lock().await;
        if let Some((until, tok)) = cached.as_ref()
            && Instant::now() < *until
        {
            return Ok(tok.clone());
        }
        let (tok, ttl) = self.fetch_token().await?;
        let ttl = Duration::from_secs(ttl.saturating_sub(60));
        *cached = Some((Instant::now() + ttl, tok.clone()));
        Ok(tok)
    }

    async fn fetch_token(&self) -> Result<(String, u64), SourceError> {
        let path = self.key_path();
        if !path.exists() {
            return Err(SourceError(format!(
                "service account key not found: {}",
                path.display()
            )));
        }
        let invalid = |e: String| SourceError(format!("invalid service account key file: {e}"));
        let text = std::fs::read_to_string(&path).map_err(|e| invalid(e.to_string()))?;
        let key: Value = serde_json::from_str(&text).map_err(|e| invalid(e.to_string()))?;
        let field = |k: &str| {
            key.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| invalid(format!("'{k}'")))
        };
        let email = field("client_email")?;
        let pem = field("private_key")?;
        let token_uri = key
            .get("token_uri")
            .and_then(Value::as_str)
            .unwrap_or(TOKEN_URI)
            .to_string();
        let now = chrono::Utc::now().timestamp();
        let claims = Claims {
            iss: &email,
            scope: SCOPES,
            aud: &token_uri,
            iat: now,
            exp: now + 3600,
        };
        let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
        header.kid = key
            .get("private_key_id")
            .and_then(Value::as_str)
            .map(str::to_string);
        let enc = jsonwebtoken::EncodingKey::from_rsa_pem(pem.as_bytes())
            .map_err(|e| invalid(e.to_string()))?;
        let assertion =
            jsonwebtoken::encode(&header, &claims, &enc).map_err(|e| invalid(e.to_string()))?;
        let req = HttpRequest::post_form(
            &token_uri,
            &[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", &assertion),
            ],
        );
        let r = self
            .transport
            .send(req)
            .await
            .map_err(|e| SourceError(e.0))?;
        let body = r.parse_json().unwrap_or(Value::Null);
        if !r.is_success() {
            let why = body
                .get("error_description")
                .or_else(|| body.get("error"))
                .map(py_str)
                .unwrap_or_else(|| r.text());
            return Err(SourceError(format!(
                "Google token exchange failed (HTTP {}): {why}",
                r.status
            )));
        }
        let tok = body
            .get("access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| SourceError("Google token exchange returned no access_token".into()))?;
        let ttl = body
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600);
        Ok((tok.to_string(), ttl))
    }

    fn range(&self, rng: Option<&str>) -> String {
        let rng = rng.unwrap_or(&self.s.gsheets.range);
        let name = &self.s.gsheets.sheet_name;
        if name.is_empty() {
            rng.to_string()
        } else {
            format!("'{name}'!{rng}")
        }
    }

    async fn values(
        &self,
        spreadsheet_id: &str,
        rng: Option<&str>,
    ) -> Result<Vec<Vec<String>>, SourceError> {
        let token = self.access_token().await?;
        let range = self.range(rng);
        let url = format!(
            "{}/{}/values/{}?alt=json",
            self.sheets_base,
            path_segment(spreadsheet_id),
            path_segment(&range)
        );
        let req = HttpRequest::get(&url).header("Authorization", format!("Bearer {token}"));
        let r = self
            .transport
            .send(req)
            .await
            .map_err(|e| SourceError(e.0))?;
        if r.status == 403 || r.status == 404 {
            return Err(SourceError(format!(
                "share this sheet with {} as Viewer (HTTP {} for spreadsheet {spreadsheet_id})",
                self.client_email(),
                r.status
            )));
        }
        if !r.is_success() {
            let msg = r
                .parse_json()
                .ok()
                .and_then(|v| v.pointer("/error/message").map(py_str))
                .unwrap_or_else(|| r.text());
            return Err(SourceError(format!(
                "Sheets API error {} for {spreadsheet_id}: <HttpError {} when requesting {url} returned \"{msg}\">",
                r.status, r.status
            )));
        }
        let v = r.parse_json().map_err(SourceError)?;
        Ok(v.get("values")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|row| {
                        row.as_array()
                            .map(|cells| cells.iter().map(py_str).collect())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

/// Percent-encode one URL path segment.
fn path_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[async_trait]
impl SourceAdapter for GsheetsSource {
    fn name(&self) -> &str {
        "gsheets"
    }

    async fn health(&self) -> (bool, String) {
        let path = self.key_path();
        if !path.exists() {
            return (
                false,
                format!("service account key not found: {}", path.display()),
            );
        }
        let sheets = self.s.gsheets.sheets_in_order();
        if sheets.is_empty() {
            return (
                false,
                format!(
                    "key OK, but no spreadsheets configured: add ids under [gsheets.sheets] in config.toml \
                     and share each sheet with {} as Viewer",
                    self.client_email()
                ),
            );
        }
        let mut problems = Vec::new();
        for (lang, sid) in sheets {
            if let Err(e) = self.values(&sid, Some("A1:B1")).await {
                problems.push(format!("{lang}: {e}"));
            }
        }
        if problems.is_empty() {
            (true, "ok".into())
        } else {
            (false, problems.join("; "))
        }
    }

    async fn inspect(&self, limit: usize) -> Result<Vec<Value>, SourceError> {
        let mut out = Vec::new();
        for (lang, sid) in self.s.gsheets.sheets_in_order() {
            let rows = self.values(&sid, None).await?;
            let rows: Vec<_> = rows.into_iter().take(limit + 1).collect();
            out.push(json!({"language": lang, "spreadsheet_id": sid, "rows": rows}));
        }
        Ok(out)
    }

    async fn fetch(&self, _updated_after: Option<&str>) -> Result<FetchResult, SourceError> {
        let mut notes = Vec::new();
        for (lang, sid) in self.s.gsheets.sheets_in_order() {
            notes.extend(rows_to_notes(&self.values(&sid, None).await?, &sid, &lang));
        }
        Ok(FetchResult {
            notes,
            cursor: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{HttpResponse, MockTransport};

    fn r(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|row| row.iter().map(|c| c.to_string()).collect())
            .collect()
    }

    #[test]
    fn test_sheets_identity_stable() {
        let a = rows_to_notes(
            &r(&[&["Expression", "Comment"], &["Skakać", "x"], &[], &["dom"]]),
            "S",
            "pl",
        );
        let b = rows_to_notes(
            &r(&[
                &["Expression", "Comment"],
                &["dom", "new"],
                &["  skakać ", "other"],
                &["", "z"],
            ]),
            "S",
            "pl",
        );
        let ids = |v: &[SourceNoteIn]| {
            let mut x: Vec<_> = v.iter().map(|n| n.source_id.clone()).collect();
            x.sort();
            x
        };
        assert_eq!(ids(&a), ids(&b));
        assert_eq!(ids(&a), ["S:dom", "S:skakać"]);
        assert!(a.iter().all(|n| n.language_hint.as_deref() == Some("pl")));
    }

    #[test]
    fn test_sheets_row1_header_only_if_it_looks_like_one() {
        let texts = |rows: &[&[&str]]| -> Vec<String> {
            rows_to_notes(&r(rows), "S", "fr")
                .into_iter()
                .map(|n| n.text)
                .collect()
        };
        assert_eq!(texts(&[&["Bonjour"], &["Merci"]]), ["Bonjour", "Merci"]);
        assert_eq!(texts(&[&["Expression", "Comment"], &["Merci"]]), ["Merci"]);
        assert_eq!(texts(&[&["expression"], &["Merci"]]), ["Merci"]);
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        settings: Settings,
    }

    fn fixture(with_key: bool) -> Fixture {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let mut s = Settings {
            root: dir.path().to_path_buf(),
            ..Settings::default()
        };
        s.gsheets.sheets.insert("pl".into(), "SHEETPL".into());
        if with_key {
            let p = s.path(&s.gsheets.service_account_file);
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(
                &p,
                r#"{"client_email": "bot@proj.iam.gserviceaccount.com"}"#,
            );
        }
        Fixture {
            _dir: dir,
            settings: s,
        }
    }

    fn source(f: &Fixture, status: u16, values: Value) -> GsheetsSource {
        let t = MockTransport::shared(move |req| {
            assert!(req.url.contains("/SHEETPL/values/"), "{}", req.url);
            assert_eq!(req.header_value("authorization"), Some("Bearer tok"));
            Ok(HttpResponse::json(status, &json!({"values": values})))
        });
        GsheetsSource::new(Arc::new(f.settings.clone()), t).with_static_token("tok")
    }

    #[tokio::test]
    async fn test_gsheets_health_missing_key() {
        let f = fixture(false);
        let (ok, msg) = source(&f, 200, json!([])).health().await;
        assert!(!ok && msg.contains("not found"));
    }

    #[tokio::test]
    async fn test_gsheets_health_ok_and_fetch() {
        let f = fixture(true);
        let src = source(&f, 200, json!([["Expression", "Comment"], ["dom", "x"]]));
        assert_eq!(src.health().await, (true, "ok".into()));
        let res = src.fetch(None).await.unwrap_or_default();
        let ids: Vec<_> = res.notes.iter().map(|n| n.source_id.as_str()).collect();
        assert_eq!(ids, ["SHEETPL:dom"]);
    }

    #[tokio::test]
    async fn test_gsheets_health_share_hint() {
        for code in [403, 404] {
            let f = fixture(true);
            let (ok, msg) = source(&f, code, json!([])).health().await;
            assert!(!ok);
            assert!(
                msg.contains("share this sheet with bot@proj.iam.gserviceaccount.com as Viewer"),
                "{msg}"
            );
        }
    }

    #[tokio::test]
    async fn test_gsheets_fetch_error_is_readable() {
        let f = fixture(true);
        let err = source(&f, 403, json!([])).fetch(None).await.err();
        assert!(err.is_some_and(|e| e.0.contains("as Viewer")));
    }

    #[test]
    fn range_quotes_sheet_name_and_path_is_encoded() {
        let mut s = Settings::default();
        s.gsheets.sheet_name = "Words".into();
        s.gsheets.range = "A:B".into();
        let src = GsheetsSource::new(
            Arc::new(s),
            MockTransport::shared(|_| Ok(HttpResponse::new(200))),
        );
        assert_eq!(src.range(None), "'Words'!A:B");
        assert_eq!(path_segment("'Words'!A:B"), "%27Words%27%21A%3AB");
    }
}
