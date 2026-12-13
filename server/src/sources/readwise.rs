//! Readwise export API (Kindle highlights). Only "pink" highlights (tag or colour filter) become source notes.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value, json};

use super::{FetchResult, SourceAdapter, SourceError, get_str, non_empty, py_str};
use crate::config::Settings;
use crate::http::{HttpRequest, HttpResponse, SharedTransport, with_query};
use crate::models::SourceNoteIn;
use crate::py;

pub const BASE: &str = "https://readwise.io/api/v2";

/// `pink_filter`: alternatives joined with '|', each 'tag:<n>' or 'color:<n>'.
pub fn matches(highlight: &Value, pink_filter: &str) -> bool {
    if pink_filter.is_empty() {
        return false;
    }
    let tags: Vec<String> = highlight
        .get("tags")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|t| py::lower(&get_str(t, "name"))).collect())
        .unwrap_or_default();
    let color = py::lower(&get_str(highlight, "color"));
    for alt in pink_filter.split('|') {
        let alt = py::strip(alt);
        let (kind, val) = alt.split_once(':').unwrap_or((alt, ""));
        let val = py::lower(val);
        if kind == "tag" && tags.contains(&val) {
            return true;
        }
        if kind == "color" && val == color {
            return true;
        }
    }
    false
}

pub struct ReadwiseSource {
    s: Arc<Settings>,
    transport: SharedTransport,
}

impl ReadwiseSource {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        Self { s, transport }
    }

    fn req(&self, url: &str) -> HttpRequest {
        HttpRequest::get(url).header("Authorization", format!("Token {}", self.s.readwise_token))
    }

    async fn get(&self, url: &str) -> Result<HttpResponse, SourceError> {
        for _ in 0..5 {
            let r = self
                .transport
                .send(self.req(url))
                .await
                .map_err(|e| SourceError(e.0))?;
            if r.status == 429 {
                let secs = r
                    .header("retry-after")
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(5);
                tokio::time::sleep(Duration::from_secs(secs)).await;
                continue;
            }
            if let Some(e) = r.status_error(url) {
                return Err(SourceError(e));
            }
            return Ok(r);
        }
        Err(SourceError("Readwise: rate-limited too many times".into()))
    }

    /// Every book from `/export/`, following `nextPageCursor`. `stop_after` limits the books collected.
    async fn pages(
        &self,
        updated_after: Option<&str>,
        stop_after: Option<usize>,
    ) -> Result<Vec<Value>, SourceError> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut params: Vec<(&str, String)> = Vec::new();
            if let Some(u) = updated_after.filter(|u| !u.is_empty()) {
                params.push(("updatedAfter", u.to_string()));
            }
            if let Some(c) = &cursor {
                params.push(("pageCursor", c.clone()));
            }
            let url = with_query(&format!("{BASE}/export/"), &params);
            let data = self.get(&url).await?.parse_json().map_err(SourceError)?;
            if let Some(results) = data.get("results").and_then(Value::as_array) {
                for book in results {
                    out.push(book.clone());
                    if stop_after.is_some_and(|n| out.len() >= n) {
                        return Ok(out);
                    }
                }
            }
            cursor = data
                .get("nextPageCursor")
                .filter(|v| py::truthy(v))
                .map(py_str);
            if cursor.is_none() {
                return Ok(out);
            }
        }
    }
}

/// Python `datetime.now(timezone.utc).isoformat()`.
fn utc_isoformat_now() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.6f+00:00")
        .to_string()
}

#[async_trait]
impl SourceAdapter for ReadwiseSource {
    fn name(&self) -> &str {
        "readwise"
    }

    async fn health(&self) -> (bool, String) {
        if self.s.readwise_token.is_empty() {
            return (false, "READWISE_TOKEN not set".into());
        }
        match self
            .transport
            .send(self.req(&format!("{BASE}/auth/")))
            .await
        {
            Ok(r) if r.status == 204 => (true, "ok".into()),
            Ok(r) => (false, format!("HTTP {}", r.status)),
            Err(e) => (false, e.0),
        }
    }

    async fn inspect(&self, limit: usize) -> Result<Vec<Value>, SourceError> {
        self.pages(None, Some(limit.max(1))).await
    }

    async fn fetch(&self, updated_after: Option<&str>) -> Result<FetchResult, SourceError> {
        let started = utc_isoformat_now();
        let mut notes = Vec::new();
        for book in self.pages(updated_after, None).await? {
            let Some(highlights) = book.get("highlights").and_then(Value::as_array) else {
                continue;
            };
            let book_meta: Map<String, Value> = book
                .as_object()
                .map(|o| {
                    o.iter()
                        .filter(|(k, _)| k.as_str() != "highlights")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect()
                })
                .unwrap_or_default();
            for h in highlights {
                if h.get("is_deleted").is_some_and(py::truthy)
                    || !matches(h, &self.s.readwise.pink_filter)
                {
                    continue;
                }
                let text = py::strip(&get_str(h, "text")).to_string();
                if text.is_empty() {
                    continue;
                }
                let id = h
                    .get("id")
                    .map(py_str)
                    .ok_or_else(|| SourceError("'id'".into()))?;
                let mut n = SourceNoteIn::new("readwise", &id, &text);
                n.book_title = book
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                n.author = book
                    .get("author")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                n.source_updated_at = non_empty(get_str(h, "updated"))
                    .or_else(|| non_empty(get_str(h, "highlighted_at")));
                n.raw = json!({"highlight": h, "book": book_meta});
                notes.push(n);
            }
        }
        Ok(FetchResult {
            notes,
            cursor: Some(started),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn settings() -> Settings {
        let mut s = Settings::default();
        s.readwise.pink_filter = "tag:pink|color:pink".into();
        s.readwise_token = "t".into();
        s
    }

    #[tokio::test]
    async fn test_readwise_pink_filter_and_pagination() {
        let h = |i: i64, tags: &[&str], color: &str| {
            json!({"id": i, "text": format!("w{i}"),
                   "tags": tags.iter().map(|t| json!({"name": t})).collect::<Vec<_>>(),
                   "color": color, "updated": "2024-01-01T00:00:00Z"})
        };
        let p1 = json!({"results": [{"title": "B", "author": "A", "highlights": [h(1, &["pink"], ""), h(2, &[], "")]}],
                        "nextPageCursor": "c2"});
        let p2 = json!({"results": [{"title": "B2", "author": "A2", "highlights": [h(3, &[], "pink"), h(4, &["blue"], "")]}],
                        "nextPageCursor": null});
        let t = MockTransport::shared(move |req| {
            let cur = req.query().into_iter().find(|(k, _)| k == "pageCursor");
            Ok(HttpResponse::json(
                200,
                if cur.is_some() { &p2 } else { &p1 },
            ))
        });
        let res = ReadwiseSource::new(Arc::new(settings()), t)
            .fetch(None)
            .await
            .unwrap_or_default();
        let ids: Vec<_> = res.notes.iter().map(|n| n.source_id.as_str()).collect();
        assert_eq!(ids, ["1", "3"]);
        assert_eq!(res.notes[0].book_title.as_deref(), Some("B"));
        assert!(res.cursor.is_some());
    }

    #[test]
    fn matches_is_case_insensitive() {
        assert!(matches(&json!({"tags": [{"name": "Pink"}]}), "tag:pink"));
        assert!(matches(&json!({"color": "PINK"}), " color:Pink "));
        assert!(!matches(&json!({"color": "pink"}), ""));
    }
}
