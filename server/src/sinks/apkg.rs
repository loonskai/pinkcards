//! `.apkg` writer (Export). In-house port of the parts of Python `genanki` the backend used:
//! one cloze model, one deck per deck name, notes with a stable GUID, media files.
//!
//! Chosen over `genanki-rs` 0.4.0 (2023, rusqlite 0.25) and `genanki-rs-rev` 0.3.0 (rusqlite 0.38, no licence):
//! both link their own `libsqlite3-sys`, which cannot coexist with the one sqlx links (`links = "sqlite3"`).
//! The model id, deck ids (`int(sha1(name)[:8], 16)`) and note GUIDs (`genanki.guid_for(text, expression)`) are
//! reproduced exactly, so re-importing updates existing notes instead of duplicating them.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde_json::{Map, Value, json};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use super::{PushResult, base_name, card_id, field, tags};
use crate::config::Settings;
use crate::tts::base::re;

const APKG_SCHEMA: &str = include_str!("apkg_sql/schema.sql");
const APKG_COL: &str = include_str!("apkg_sql/col.sql");
const CLOZE: i64 = 1;
const LATEX_PRE: &str = "\\documentclass[12pt]{article}\n\\special{papersize=3in,5in}\n\\usepackage[utf8]{inputenc}\n\\usepackage{amssymb,amsmath}\n\\pagestyle{empty}\n\\setlength{\\parindent}{0in}\n\\begin{document}\n";
const LATEX_POST: &str = "\\end{document}";

const BASE91: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-./:;<=>?@[]^_`{|}~";

static CLOZE_FIELD_RE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\{\{[^}]*?cloze:(?:[^}]?:)*(.+?)\}\}"));
static CLOZE_FIELD_RE2: LazyLock<Regex> = LazyLock::new(|| re(r"<%cloze:(.+?)%>"));
static CLOZE_NUM_RE: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\{\{c(\d+)::.+?\}\}"));

/// `genanki.guid_for(*values)`: base91 of the first 8 bytes of sha256("__".join(values)).
pub fn guid_for(values: &[&str]) -> String {
    let digest = Sha256::digest(values.join("__").as_bytes());
    let mut n = digest[..8]
        .iter()
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
    let mut rev = Vec::new();
    while n > 0 {
        rev.push(BASE91[(n % 91) as usize]);
        n /= 91;
    }
    rev.reverse();
    String::from_utf8_lossy(&rev).into_owned()
}

/// `int(hashlib.sha1(name.encode()).hexdigest()[:8], 16)`.
pub fn deck_id(name: &str) -> i64 {
    let d = Sha1::digest(name.as_bytes());
    i64::from(u32::from_be_bytes([d[0], d[1], d[2], d[3]]))
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct ApkgError(pub String);

impl From<sqlx::Error> for ApkgError {
    fn from(e: sqlx::Error) -> Self {
        Self(e.to_string())
    }
}

impl From<std::io::Error> for ApkgError {
    fn from(e: std::io::Error) -> Self {
        Self(e.to_string())
    }
}

pub struct ApkgSink {
    s: Arc<Settings>,
    /// AnkiConnect `modelTemplates` output: `{name: {Front, Back}}`.
    templates: Option<Map<String, Value>>,
    css: String,
    pub last_path: Option<PathBuf>,
}

struct NoteRow {
    deck_id: i64,
    guid: String,
    fields: Vec<String>,
    tags: Vec<String>,
}

impl ApkgSink {
    pub fn new(s: Arc<Settings>, templates: Option<Map<String, Value>>, css: String) -> Self {
        Self {
            s,
            templates,
            css,
            last_path: None,
        }
    }

    fn loaded(&self) -> Option<&Map<String, Value>> {
        self.templates.as_ref().filter(|t| !t.is_empty())
    }

    pub fn health(&self) -> (bool, String) {
        if self.loaded().is_some() {
            (true, "ok".into())
        } else {
            (false, "templates not loaded (fetch via AnkiConnect)".into())
        }
    }

    /// `[(name, qfmt, afmt)]` from the AnkiConnect templates.
    fn tmpls(&self) -> Vec<(String, String, String)> {
        self.loaded()
            .map(|t| {
                t.iter()
                    .map(|(n, v)| {
                        let get =
                            |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                        (n.clone(), get("Front"), get("Back"))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// genanki `Model.to_json`.
    fn model_json(&self, timestamp: f64, did: i64) -> Result<Value, ApkgError> {
        let tmpls = self.tmpls();
        let names = &self.s.anki.expected_fields;
        let flds: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(i, f)| {
                json!({"name": f, "ord": i, "font": "Liberation Sans", "media": [], "rtl": false,
                       "size": 20, "sticky": false})
            })
            .collect();
        let tj: Vec<Value> = tmpls
            .iter()
            .enumerate()
            .map(|(i, (n, q, a))| {
                json!({"name": n, "qfmt": q, "afmt": a, "ord": i, "bafmt": "", "bqfmt": "",
                       "bfont": "", "bsize": 0, "did": null})
            })
            .collect();
        let qfmts: Vec<&str> = tmpls.iter().map(|(_, q, _)| q.as_str()).collect();
        Ok(json!({
            "css": self.css, "did": did, "flds": flds, "id": self.s.apkg.model_id.to_string(),
            "latexPost": LATEX_POST, "latexPre": LATEX_PRE, "latexsvg": false,
            "mod": timestamp as i64, "name": self.s.anki.note_type, "req": model_req(names, &qfmts)?,
            "sortf": 0, "tags": [], "tmpls": tj, "type": CLOZE, "usn": -1, "vers": [],
        }))
    }

    /// Card ords for a note (`Note._cloze_cards`): one per distinct `{{cN::…}}` in the cloze field(s).
    fn card_ords(&self, fields: &[String]) -> BTreeSet<i64> {
        let qfmt = self
            .tmpls()
            .first()
            .map(|t| t.1.clone())
            .unwrap_or_default();
        let mut names: BTreeSet<String> = CLOZE_FIELD_RE
            .captures_iter(&qfmt)
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
            .collect();
        names.extend(
            CLOZE_FIELD_RE2
                .captures_iter(&qfmt)
                .filter_map(|c| c.get(1).map(|m| m.as_str().to_string())),
        );
        let mut ords = BTreeSet::new();
        for name in names {
            let value = self
                .s
                .anki
                .expected_fields
                .iter()
                .position(|f| *f == name)
                .and_then(|i| fields.get(i))
                .map(String::as_str)
                .unwrap_or("");
            for c in CLOZE_NUM_RE.captures_iter(value) {
                if let Some(n) = c.get(1).and_then(|m| m.as_str().parse::<i64>().ok())
                    && n > 0
                {
                    ords.insert(n - 1);
                }
            }
        }
        ords
    }

    /// Write `cards-<local time>.apkg` into `apkg.export_dir`. Every card is reported as exported.
    pub async fn push(
        &mut self,
        cards: &[Map<String, Value>],
    ) -> Result<Vec<PushResult>, ApkgError> {
        if self.loaded().is_none() {
            return Err(ApkgError("templates not loaded".into()));
        }
        let audio_dir = self.s.audio_dir();
        let mut deck_order: Vec<(String, i64)> = Vec::new();
        let mut media: Vec<PathBuf> = Vec::new();
        let mut notes = Vec::new();
        for c in cards {
            let deck = field(c, "deck").to_string();
            if !deck_order.iter().any(|(n, _)| *n == deck) {
                deck_order.push((deck.clone(), deck_id(&deck)));
            }
            let mut audio = String::new();
            let af = field(c, "audio_file");
            if !af.is_empty() {
                let path = audio_dir.join(base_name(af));
                if path.is_file() {
                    audio = format!("[sound:{}]", base_name(&path.to_string_lossy()));
                    media.push(path);
                }
            }
            let fields = vec![
                field(c, "text").to_string(),
                field(c, "expression").to_string(),
                field(c, "translation").to_string(),
                field(c, "hint").to_string(),
                field(c, "note").to_string(),
                audio,
            ];
            if fields.len() != self.s.anki.expected_fields.len() {
                return Err(ApkgError(format!(
                    "Number of fields in Model does not match number of fields in Note: model has {} fields, \
                     but note has {} fields.",
                    self.s.anki.expected_fields.len(),
                    fields.len()
                )));
            }
            notes.push(NoteRow {
                deck_id: deck_id(&deck),
                guid: guid_for(&[field(c, "text"), field(c, "expression")]),
                fields,
                tags: tags(c).iter().map(|t| t.replace(' ', "_")).collect(),
            });
        }
        let out_dir = self.s.path(&self.s.apkg.export_dir);
        tokio::fs::create_dir_all(&out_dir).await?;
        let path = out_dir.join(format!(
            "cards-{}.apkg",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        let timestamp = chrono::Utc::now().timestamp_micros() as f64 / 1e6;
        let tmp = tempfile::Builder::new().suffix(".anki2").tempfile()?;
        self.write_collection(tmp.path(), timestamp, &deck_order, &notes)
            .await?;
        let db_path = tmp.path().to_path_buf();
        let out = path.clone();
        tokio::task::spawn_blocking(move || write_zip(&out, &db_path, &media))
            .await
            .map_err(|e| ApkgError(e.to_string()))??;
        drop(tmp);
        self.last_path = Some(path);
        Ok(cards
            .iter()
            .map(|c| PushResult::ok(card_id(c), None))
            .collect())
    }

    /// genanki `Package.write_to_db`. sqlx runs SQLite on its own worker thread, off the async executor.
    async fn write_collection(
        &self,
        db: &Path,
        timestamp: f64,
        decks: &[(String, i64)],
        notes: &[NoteRow],
    ) -> Result<(), ApkgError> {
        let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db.display()))?
            .create_if_missing(true);
        let mut conn = SqliteConnection::connect_with(&opts).await?;
        let mut tx = conn.begin().await?;
        sqlx::raw_sql(APKG_SCHEMA).execute(&mut *tx).await?;
        sqlx::raw_sql(APKG_COL).execute(&mut *tx).await?;

        let (decks_json, models_json): (String, String) =
            sqlx::query_as("SELECT decks, models FROM col")
                .fetch_one(&mut *tx)
                .await?;
        let mut deck_map: Map<String, Value> =
            serde_json::from_str(&decks_json).unwrap_or_default();
        let mut model_map: Map<String, Value> =
            serde_json::from_str(&models_json).unwrap_or_default();
        for (name, id) in decks {
            deck_map.insert(id.to_string(), deck_json(*id, name));
            // genanki rewrites the model per deck with did = that deck: the last deck wins.
            model_map.insert(
                self.s.apkg.model_id.to_string(),
                self.model_json(timestamp, *id)?,
            );
        }
        sqlx::query("UPDATE col SET decks = ?, models = ?")
            .bind(Value::Object(deck_map).to_string())
            .bind(Value::Object(model_map).to_string())
            .execute(&mut *tx)
            .await?;

        let mut next_id = (timestamp * 1000.0) as i64;
        let mut take_id = || {
            let id = next_id;
            next_id += 1;
            id
        };
        let mod_ = timestamp as i64;
        // Notes are written deck by deck, in the order decks first appear.
        for (_, did) in decks {
            for n in notes.iter().filter(|n| n.deck_id == *did) {
                let nid = take_id();
                sqlx::query("INSERT INTO notes VALUES(?,?,?,?,?,?,?,?,?,?,?)")
                    .bind(nid)
                    .bind(&n.guid)
                    .bind(self.s.apkg.model_id)
                    .bind(mod_)
                    .bind(-1)
                    .bind(format!(" {} ", n.tags.join(" ")))
                    .bind(n.fields.join("\x1f"))
                    .bind(&n.fields[0])
                    .bind(0)
                    .bind(0)
                    .bind("")
                    .execute(&mut *tx)
                    .await?;
                for ord in self.card_ords(&n.fields) {
                    sqlx::query("INSERT INTO cards VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
                        .bind(take_id())
                        .bind(nid)
                        .bind(did)
                        .bind(ord)
                        .bind(mod_)
                        .bind(-1)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind(0)
                        .bind("")
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        tx.commit().await?;
        conn.close().await?;
        Ok(())
    }
}

fn deck_json(id: i64, name: &str) -> Value {
    json!({
        "collapsed": false, "conf": 1, "desc": "", "dyn": 0, "extendNew": 0, "extendRev": 50,
        "id": id, "lrnToday": [163, 2], "mod": 1425278051, "name": name, "newToday": [163, 2],
        "revToday": [163, 0], "timeToday": [163, 23598], "usn": -1,
    })
}

/// `collection.anki2`, `media` (`{"0": "file.mp3"}`), then the media files as `0`, `1`, … (stored, as Python's
/// `zipfile` default).
fn write_zip(out: &Path, db: &Path, media: &[PathBuf]) -> Result<(), ApkgError> {
    let file = std::fs::File::create(out)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let zerr = |e: zip::result::ZipError| ApkgError(e.to_string());
    zip.start_file("collection.anki2", opts).map_err(zerr)?;
    zip.write_all(&std::fs::read(db)?)?;
    let names: Vec<String> = media
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "{}: {}",
                crate::py::json_dumps(&json!(i.to_string()), true),
                crate::py::json_dumps(&json!(base_name(&p.to_string_lossy())), true)
            )
        })
        .collect();
    zip.start_file("media", opts).map_err(zerr)?;
    zip.write_all(format!("{{{}}}", names.join(", ")).as_bytes())?;
    for (i, p) in media.iter().enumerate() {
        zip.start_file(i.to_string(), opts).map_err(zerr)?;
        zip.write_all(&std::fs::read(p)?)?;
    }
    zip.finish().map_err(zerr)?;
    Ok(())
}

// ---------- Model.req (genanki `_req`, rendered with a minimal mustache like chevron) ----------

enum Tok {
    Text(String),
    Var(String),
    Open(String, bool),
    Close(String),
}

fn tokenize(t: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(start) = rest.find("{{") {
        out.push(Tok::Text(rest[..start].to_string()));
        let after = &rest[start + 2..];
        let (inner, len) = if let Some(stripped) = after.strip_prefix('{') {
            match stripped.find("}}}") {
                Some(e) => (format!("&{}", &stripped[..e]), e + 4),
                None => break,
            }
        } else {
            match after.find("}}") {
                Some(e) => (after[..e].to_string(), e + 2),
                None => break,
            }
        };
        rest = &after[len..];
        let inner = inner.trim();
        let (sigil, name) = inner.split_at(inner.chars().next().map_or(0, char::len_utf8));
        match sigil {
            "#" => out.push(Tok::Open(name.trim().into(), false)),
            "^" => out.push(Tok::Open(name.trim().into(), true)),
            "/" => out.push(Tok::Close(name.trim().into())),
            "!" | ">" | "=" => {}
            "&" => out.push(Tok::Var(name.trim().into())),
            _ => out.push(Tok::Var(inner.into())),
        }
    }
    out.push(Tok::Text(rest.to_string()));
    out
}

fn render(toks: &[Tok], vals: &Map<String, Value>) -> String {
    let get = |n: &str| {
        vals.get(n)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let mut out = String::new();
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::Text(t) => out.push_str(t),
            Tok::Var(n) => out.push_str(&get(n)),
            Tok::Close(_) => {}
            Tok::Open(n, inverted) => {
                let mut depth = 0;
                let mut j = i + 1;
                while j < toks.len() {
                    match &toks[j] {
                        Tok::Open(m, _) if m == n => depth += 1,
                        Tok::Close(m) if m == n => {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if get(n).is_empty() == *inverted {
                    out.push_str(&render(&toks[i + 1..j.min(toks.len())], vals));
                }
                i = j;
            }
        }
        i += 1;
    }
    out
}

fn model_req(fields: &[String], qfmts: &[&str]) -> Result<Value, ApkgError> {
    const SENTINEL: &str = "SeNtInEl";
    let mut req = Vec::new();
    for (ord, qfmt) in qfmts.iter().enumerate() {
        let toks = tokenize(qfmt);
        let with = |on: &dyn Fn(&str) -> bool| -> Map<String, Value> {
            fields
                .iter()
                .map(|f| (f.clone(), json!(if on(f) { SENTINEL } else { "" })))
                .collect()
        };
        let mut required: Vec<usize> = Vec::new();
        for (i, f) in fields.iter().enumerate() {
            if !render(&toks, &with(&|x| x != f)).contains(SENTINEL) {
                required.push(i);
            }
        }
        if !required.is_empty() {
            req.push(json!([ord, "all", required]));
            continue;
        }
        for (i, f) in fields.iter().enumerate() {
            if render(&toks, &with(&|x| x == f)).contains(SENTINEL) {
                required.push(i);
            }
        }
        if required.is_empty() {
            return Err(ApkgError(format!(
                "Could not compute required fields for this template; please check the formatting of \"qfmt\": {qfmt}"
            )));
        }
        req.push(json!([ord, "any", required]));
    }
    Ok(Value::Array(req))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_for_cloze_and_plain_templates() {
        let f: Vec<String> = ["Text", "Expression"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            model_req(&f, &["{{cloze:Text}}"]).unwrap_or_default(),
            json!([[0, "all", [0, 1]]])
        );
        assert_eq!(
            model_req(
                &f,
                &["{{Text}}{{#Expression}}{{Expression}}{{/Expression}}"]
            )
            .unwrap_or_default(),
            json!([[0, "any", [0, 1]]])
        );
        assert_eq!(
            model_req(&f, &["{{Text}} {{Expression}}"]).unwrap_or_default(),
            json!([[0, "any", [0, 1]]])
        );
    }
}
