//! Zotero local API (Zotero 7, `http://localhost:23119/api/users/0`). Underline annotations become source notes.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{FetchResult, SourceAdapter, SourceError, get_str, non_empty, py_str};
use crate::config::Settings;
use crate::http::{HttpRequest, SharedTransport, with_query};
use crate::models::SourceNoteIn;
use crate::py;

const PAGE: usize = 100;

pub struct ZoteroSource {
    s: Arc<Settings>,
    base: String,
    transport: SharedTransport,
}

/// Network or HTTP-status failure (Python `httpx.HTTPError`) vs. anything else.
enum GetError {
    Http(String),
    Other(String),
}

impl From<GetError> for SourceError {
    fn from(e: GetError) -> Self {
        match e {
            GetError::Http(s) | GetError::Other(s) => SourceError(s),
        }
    }
}

impl ZoteroSource {
    pub fn new(s: Arc<Settings>, transport: SharedTransport) -> Self {
        let base = s.zotero.base_url.trim_end_matches('/').to_string();
        Self { s, base, transport }
    }

    async fn get_json(&self, path: &str, params: &[(&str, String)]) -> Result<Value, GetError> {
        let url = with_query(&format!("{}{path}", self.base), params);
        let r = self
            .transport
            .send(HttpRequest::get(&url))
            .await
            .map_err(|e| GetError::Http(e.0))?;
        if let Some(e) = r.status_error(&url) {
            return Err(GetError::Http(e));
        }
        r.parse_json().map_err(GetError::Other)
    }

    /// Annotations newest first. Stops at the first one not newer than `since`, or after `limit`.
    async fn annotations(
        &self,
        limit: Option<usize>,
        since: Option<&str>,
    ) -> Result<Vec<Value>, SourceError> {
        let mut out = Vec::new();
        let mut start = 0usize;
        loop {
            let params = [
                ("itemType", "annotation".to_string()),
                ("limit", PAGE.to_string()),
                ("start", start.to_string()),
                ("sort", "dateModified".to_string()),
                ("direction", "desc".to_string()),
            ];
            let items = self.get_json("/items", &params).await?;
            let items = items.as_array().cloned().unwrap_or_default();
            if items.is_empty() {
                return Ok(out);
            }
            for it in items {
                if let Some(since) = since.filter(|s| !s.is_empty()) {
                    let modified = get_str(it.get("data").unwrap_or(&Value::Null), "dateModified");
                    if modified.as_str() <= since {
                        return Ok(out); // sorted desc: everything after is older
                    }
                }
                out.push(it);
                if limit.is_some_and(|n| out.len() >= n) {
                    return Ok(out);
                }
            }
            start += PAGE;
        }
    }

    async fn parent_item(
        &self,
        attachment_key: &str,
        cache: &mut HashMap<String, Value>,
    ) -> Result<Value, SourceError> {
        if let Some(v) = cache.get(attachment_key) {
            return Ok(v.clone());
        }
        let info = match self.lookup_parent(attachment_key).await {
            Ok(v) => v,
            Err(GetError::Http(_)) => json!({}),
            Err(e) => return Err(e.into()),
        };
        cache.insert(attachment_key.to_string(), info.clone());
        Ok(info)
    }

    async fn lookup_parent(&self, attachment_key: &str) -> Result<Value, GetError> {
        let att = self
            .get_json(&format!("/items/{attachment_key}"), &[])
            .await?;
        let att_data = att
            .get("data")
            .cloned()
            .ok_or_else(|| GetError::Other("'data'".into()))?;
        let parent_key = get_str(&att_data, "parentItem");
        if parent_key.is_empty() {
            return Ok(json!({"title": att_data.get("title").cloned().unwrap_or(Value::Null)}));
        }
        let p = self.get_json(&format!("/items/{parent_key}"), &[]).await?;
        let p = p
            .get("data")
            .cloned()
            .ok_or_else(|| GetError::Other("'data'".into()))?;
        let names: Vec<String> = p
            .get("creators")
            .and_then(Value::as_array)
            .map(|cs| {
                cs.iter()
                    .map(|c| {
                        let name = get_str(c, "name");
                        if !name.is_empty() {
                            return name;
                        }
                        let part = |k: &str| c.get(k).map(py_str).unwrap_or_default();
                        py::strip(&format!("{} {}", part("firstName"), part("lastName")))
                            .to_string()
                    })
                    .filter(|n| !n.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Ok(json!({
            "title": p.get("title").cloned().unwrap_or(Value::Null),
            "author": names.join(", "),
            "language": p.get("language").cloned().unwrap_or(Value::Null),
        }))
    }
}

#[async_trait]
impl SourceAdapter for ZoteroSource {
    fn name(&self) -> &str {
        "zotero"
    }

    async fn health(&self) -> (bool, String) {
        let url = with_query(&format!("{}/items", self.base), &[("limit", "1".into())]);
        match self.transport.send(HttpRequest::get(&url)).await {
            Ok(r) if r.status == 200 => (true, "ok".into()),
            Ok(r) if r.status == 403 && py::lower(&r.text()).contains("not enabled") => (
                false,
                "Zotero is running but its local API is off: Zotero → Settings → Advanced → tick \
                 \"Allow other applications on this computer to communicate with Zotero\""
                    .into(),
            ),
            Ok(r) => (false, format!("HTTP {}", r.status)),
            Err(_) => (
                false,
                "Zotero not reachable (is it running with the local API enabled?)".into(),
            ),
        }
    }

    async fn inspect(&self, limit: usize) -> Result<Vec<Value>, SourceError> {
        self.annotations(Some(limit.max(1)), None).await
    }

    async fn fetch(&self, updated_after: Option<&str>) -> Result<FetchResult, SourceError> {
        let want_type = py::lower(&self.s.zotero.annotation_type);
        let color = py::lower(&self.s.zotero.color);
        let mut cache = HashMap::new();
        let mut notes = Vec::new();
        let mut newest = updated_after.map(str::to_string);
        for it in self.annotations(None, updated_after).await? {
            let d = it
                .get("data")
                .cloned()
                .ok_or_else(|| SourceError("'data'".into()))?;
            let modified = non_empty(get_str(&d, "dateModified"));
            if let Some(m) = &modified
                && newest.as_ref().is_none_or(|n| m > n)
            {
                newest = Some(m.clone());
            }
            if py::lower(&get_str(&d, "annotationType")) != want_type {
                continue;
            }
            if !color.is_empty() && py::lower(&get_str(&d, "annotationColor")) != color {
                continue;
            }
            let text = py::strip(&get_str(&d, "annotationText")).to_string();
            if text.is_empty() {
                continue;
            }
            let att = d.get("parentItem").map(py_str).unwrap_or_default();
            let parent = self.parent_item(&att, &mut cache).await?;
            let key = d
                .get("key")
                .map(py_str)
                .ok_or_else(|| SourceError("'key'".into()))?;
            let mut n = SourceNoteIn::new("zotero", &key, &text);
            n.instruction = non_empty(py::strip(&get_str(&d, "annotationComment")).to_string());
            n.book_title = parent
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string);
            n.author = non_empty(get_str(&parent, "author"));
            n.source_updated_at = modified;
            n.raw = json!({"annotation": d, "parent": parent});
            notes.push(n);
        }
        Ok(FetchResult {
            notes,
            cursor: newest,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{HttpResponse, MockTransport, TransportError};

    fn settings() -> Settings {
        let mut s = Settings::default();
        s.zotero.annotation_type = "underline".into();
        s
    }

    fn ann(k: &str, typ: &str, color: &str, modified: &str) -> Value {
        json!({"key": k, "data": {"key": k, "itemType": "annotation", "annotationType": typ,
               "annotationText": format!("t{k}"), "annotationColor": color,
               "dateModified": modified, "parentItem": "ATT"}})
    }

    fn source(s: Settings) -> ZoteroSource {
        let items = json!([
            ann("A", "underline", "#e56eee", "2024-03-02T00:00:00Z"),
            ann("B", "highlight", "#e56eee", "2024-03-01T00:00:00Z"),
            ann("C", "underline", "#ffd400", "2024-02-28T00:00:00Z"),
        ]);
        let t = MockTransport::shared(move |req| {
            let path = req.url.split('?').next().unwrap_or("");
            if path.ends_with("/items/ATT") {
                return Ok(HttpResponse::json(
                    200,
                    &json!({"data": {"parentItem": "BOOK"}}),
                ));
            }
            if path.ends_with("/items/BOOK") {
                return Ok(HttpResponse::json(
                    200,
                    &json!({"data": {"title": "Book", "language": "pl",
                            "creators": [{"firstName": "Jan", "lastName": "Kowalski"}]}}),
                ));
            }
            let first = req.query().iter().any(|(k, v)| k == "start" && v == "0");
            let empty = json!([]);
            Ok(HttpResponse::json(200, if first { &items } else { &empty }))
        });
        ZoteroSource::new(Arc::new(s), t)
    }

    fn ids(r: &FetchResult) -> Vec<String> {
        r.notes.iter().map(|n| n.source_id.clone()).collect()
    }

    #[tokio::test]
    async fn test_zotero_underline_filter_and_cursor() {
        let src = source(settings());
        let res = src.fetch(None).await.unwrap_or_default();
        assert_eq!(ids(&res), ["A", "C"]); // underlines of any colour; highlight ignored
        assert_eq!(res.notes[0].book_title.as_deref(), Some("Book"));
        assert_eq!(res.notes[0].author.as_deref(), Some("Jan Kowalski"));
        assert_eq!(res.cursor.as_deref(), Some("2024-03-02T00:00:00Z"));
        let again = src.fetch(res.cursor.as_deref()).await.unwrap_or_default();
        assert!(again.notes.is_empty()); // nothing newer
        let mut s = settings();
        s.zotero.color = "#ffd400".into();
        assert_eq!(ids(&source(s).fetch(None).await.unwrap_or_default()), ["C"]);
    }

    #[tokio::test]
    async fn test_zotero_health_messages() {
        let mk = |status: u16, body: &'static str| {
            ZoteroSource::new(
                Arc::new(settings()),
                MockTransport::shared(move |_| {
                    Ok(HttpResponse::bytes(
                        status,
                        "text/plain",
                        body.as_bytes().to_vec(),
                    ))
                }),
            )
        };
        assert_eq!(mk(200, "[]").health().await, (true, "ok".into()));
        let (ok, msg) = mk(403, "Local API is not enabled").health().await;
        assert!(!ok && msg.contains("Allow other applications"));
        assert_eq!(mk(500, "x").health().await, (false, "HTTP 500".into()));
        let boom = ZoteroSource::new(
            Arc::new(settings()),
            MockTransport::shared(|_| Err(TransportError("refused".into()))),
        );
        let (ok, msg) = boom.health().await;
        assert!(!ok && msg.contains("not reachable"));
    }
}
