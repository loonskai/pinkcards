//! One SQLite connection, numbered migrations via `PRAGMA user_version`, the events log (`store/db.py`).
//!
//! Rows are returned as JSON objects in column order (like `dict(sqlite3.Row)`), with the JSON text columns
//! (`grammar`, `tags`, `raw`, `details`) parsed when non-empty. The single connection sits behind a mutex,
//! which serialises access the way the Python `Store` did.

pub mod backup;

use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;

use serde_json::{Map, Value};
use sqlx::sqlite::{SqliteArguments, SqliteConnectOptions, SqliteRow};
use sqlx::{
    Arguments, AssertSqlSafe, Column, Connection, Row, SqliteConnection, TypeInfo, ValueRef,
};
use tokio::sync::Mutex;

use crate::dedup::normalize;
use crate::models::{SourceNoteIn, note_status};
use crate::py;

/// Schema source: the numbered migrations (copied byte for byte from the former Python backend).
pub const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../migrations/001_init.sql")),
    (2, include_str!("../../migrations/002_audio.sql")),
    (3, include_str!("../../migrations/003_details.sql")),
    (4, include_str!("../../migrations/004_settings.sql")),
];

pub type Row_ = Map<String, Value>;

const JSON_COLS: &[&str] = &["grammar", "tags", "raw", "details"];

pub const CARD_COLS: &[&str] = &[
    "source_note_id",
    "parent_card_id",
    "kind",
    "language",
    "language_confidence",
    "language_reason",
    "text",
    "expression",
    "form_used",
    "is_base_form",
    "grammar",
    "translation",
    "hint",
    "note",
    "tags",
    "deck",
    "meaning_gloss_ru",
    "already_known",
    "status",
    "anki_note_id",
    "error",
    "model",
    "prompt_version",
    "regen_instruction",
    "audio_file",
    "audio_text_hash",
    "audio_model",
    "audio_voice",
    "audio_error",
    "audio_at",
    "details",
    "details_stale",
];
const AUDIO_COLS: &[&str] = &[
    "audio_file",
    "audio_text_hash",
    "audio_model",
    "audio_voice",
    "audio_error",
    "audio_at",
];

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("unknown card fields: {0}")]
    UnknownFields(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// `datetime.now(timezone.utc).isoformat(timespec="seconds")`.
pub fn now() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

/// Open (creating parent dirs and the file if needed) and migrate.
pub async fn connect(path: &Path) -> Result<SqliteConnection> {
    let p = path.to_string_lossy();
    let opts = if p == ":memory:" {
        SqliteConnectOptions::from_str("sqlite::memory:")?
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
    }
    .foreign_keys(true);
    let mut conn = SqliteConnection::connect_with(&opts).await?;
    migrate(&mut conn).await?;
    Ok(conn)
}

pub async fn user_version(conn: &mut SqliteConnection) -> Result<i64> {
    Ok(sqlx::query_scalar::<_, i64>("PRAGMA user_version")
        .fetch_one(&mut *conn)
        .await?)
}

/// Apply every migration newer than `PRAGMA user_version`. A database at the latest version is not touched.
pub async fn migrate(conn: &mut SqliteConnection) -> Result<()> {
    let version = user_version(conn).await?;
    for (n, sql) in MIGRATIONS {
        if *n > version {
            sqlx::raw_sql(*sql).execute(&mut *conn).await?;
            sqlx::raw_sql(AssertSqlSafe(format!("PRAGMA user_version={n}")))
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}

fn decode_row(r: &SqliteRow) -> Row_ {
    let mut m = Map::new();
    for (i, col) in r.columns().iter().enumerate() {
        let name = col.name().to_string();
        let v = match r.try_get_raw(i) {
            Ok(raw) if raw.is_null() => Value::Null,
            Ok(raw) => match raw.type_info().name() {
                "INTEGER" | "BOOLEAN" => r.try_get::<i64, _>(i).map_or(Value::Null, Value::from),
                "REAL" => r.try_get::<f64, _>(i).map_or(Value::Null, Value::from),
                "BLOB" => r.try_get::<Vec<u8>, _>(i).map_or(Value::Null, |b| {
                    Value::from(String::from_utf8_lossy(&b).into_owned())
                }),
                _ => r.try_get::<String, _>(i).map_or(Value::Null, Value::from),
            },
            Err(_) => Value::Null,
        };
        let v = if JSON_COLS.contains(&name.as_str()) {
            match &v {
                Value::String(s) if !s.is_empty() => serde_json::from_str(s).unwrap_or(v.clone()),
                _ => v,
            }
        } else {
            v
        };
        m.insert(name, v);
    }
    m
}

/// Bind a JSON value as a SQLite parameter the way `sqlite3` adapts Python values.
fn bind(args: &mut SqliteArguments, v: &Value) {
    let r = match v {
        Value::Null => args.add(None::<String>),
        Value::Bool(b) => args.add(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => args.add(i),
            None => args.add(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => args.add(s.clone()),
        other => args.add(py::json_dumps(other, false)),
    };
    if let Err(e) = r {
        tracing::error!("cannot bind parameter: {e}");
    }
}

fn args_of(vals: &[Value]) -> SqliteArguments {
    let mut a = SqliteArguments::default();
    for v in vals {
        bind(&mut a, v);
    }
    a
}

fn opt(s: Option<&str>) -> Value {
    s.map_or(Value::Null, Value::from)
}

/// Encode a JSON column the way `insert_card`/`update_card` do (`json.dumps(..., ensure_ascii=False)`
/// unless already a string).
fn encode_json_cols(f: &mut [(String, Value)]) {
    for (k, v) in f.iter_mut() {
        if JSON_COLS.contains(&k.as_str()) && !v.is_null() && !v.is_string() {
            *v = Value::String(py::json_dumps(v, false));
        }
    }
}

pub struct Store {
    conn: Mutex<SqliteConnection>,
}

/// An event to append to the events log.
pub struct Event<'a> {
    pub entity: &'a str,
    pub entity_id: String,
    pub event: &'a str,
    pub old: Option<String>,
    pub new: Option<String>,
    pub detail: Option<String>,
}

async fn log_on(conn: &mut SqliteConnection, e: Event<'_>) -> Result<()> {
    sqlx::query(
        "INSERT INTO events(at,entity,entity_id,event,old,new,detail) VALUES (?,?,?,?,?,?,?)",
    )
    .bind(now())
    .bind(e.entity)
    .bind(e.entity_id)
    .bind(e.event)
    .bind(e.old)
    .bind(e.new)
    .bind(e.detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn fetch_all(conn: &mut SqliteConnection, sql: &str, vals: &[Value]) -> Result<Vec<Row_>> {
    let rows = sqlx::query_with(AssertSqlSafe(sql.to_owned()), args_of(vals))
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.iter().map(decode_row).collect())
}

async fn fetch_one(conn: &mut SqliteConnection, sql: &str, vals: &[Value]) -> Result<Option<Row_>> {
    let row = sqlx::query_with(AssertSqlSafe(sql.to_owned()), args_of(vals))
        .fetch_optional(&mut *conn)
        .await?;
    Ok(row.as_ref().map(decode_row))
}

async fn exec(conn: &mut SqliteConnection, sql: &str, vals: &[Value]) -> Result<u64> {
    Ok(
        sqlx::query_with(AssertSqlSafe(sql.to_owned()), args_of(vals))
            .execute(&mut *conn)
            .await?
            .rows_affected(),
    )
}

fn str_of(r: &Row_, k: &str) -> Option<String> {
    r.get(k).and_then(Value::as_str).map(str::to_string)
}

impl Store {
    pub fn new(conn: SqliteConnection) -> Self {
        Self {
            conn: Mutex::new(conn),
        }
    }

    pub async fn open(path: &Path) -> Result<Self> {
        Ok(Self::new(connect(path).await?))
    }

    /// Fresh in-memory database with the full schema (tests).
    pub async fn memory() -> Result<Self> {
        Self::open(Path::new(":memory:")).await
    }

    pub async fn user_version(&self) -> Result<i64> {
        user_version(&mut *self.conn.lock().await).await
    }

    /// Run arbitrary read SQL (tests, `inspect`).
    pub async fn query(&self, sql: &str, vals: &[Value]) -> Result<Vec<Row_>> {
        fetch_all(&mut *self.conn.lock().await, sql, vals).await
    }

    /// Run arbitrary write SQL (tests).
    pub async fn execute(&self, sql: &str, vals: &[Value]) -> Result<u64> {
        exec(&mut *self.conn.lock().await, sql, vals).await
    }

    /// `VACUUM INTO` a consistent copy of the open database.
    pub async fn vacuum_into(&self, dest: &Path) -> Result<()> {
        let mut c = self.conn.lock().await;
        sqlx::query("VACUUM INTO ?")
            .bind(dest.to_string_lossy().into_owned())
            .execute(&mut *c)
            .await?;
        Ok(())
    }

    // ---- events ----
    pub async fn log(&self, e: Event<'_>) -> Result<()> {
        log_on(&mut *self.conn.lock().await, e).await
    }

    pub async fn events(&self) -> Result<Vec<Row_>> {
        self.query("SELECT * FROM events ORDER BY id", &[]).await
    }

    // ---- sync state ----
    pub async fn get_sync_state(&self, source: &str) -> Result<Row_> {
        let mut c = self.conn.lock().await;
        get_sync_state_on(&mut c, source).await
    }

    pub async fn set_sync_state(&self, source: &str, updated_after: Option<&str>) -> Result<()> {
        let mut c = self.conn.lock().await;
        let cur = get_sync_state_on(&mut c, source).await?;
        let value = match updated_after.filter(|s| !s.is_empty()) {
            Some(u) => Value::from(u),
            None => cur.get("updated_after").cloned().unwrap_or(Value::Null),
        };
        exec(
            &mut c,
            "INSERT INTO sync_state(source,updated_after,last_run_at) VALUES (?,?,?) \
             ON CONFLICT(source) DO UPDATE SET updated_after=excluded.updated_after, last_run_at=excluded.last_run_at",
            &[Value::from(source), value, Value::from(now())],
        )
        .await?;
        Ok(())
    }

    // ---- source notes ----
    /// Insert new notes; for known ones refresh metadata only (status is never reset). Returns #new.
    pub async fn upsert_source_notes(&self, notes: &[SourceNoteIn]) -> Result<usize> {
        let mut c = self.conn.lock().await;
        let mut tx = c.begin().await?;
        let mut new = 0;
        for n in notes {
            let id = n.id();
            let raw = Value::from(py::json_dumps(&n.raw, true));
            let exists = fetch_one(
                &mut tx,
                "SELECT 1 FROM source_notes WHERE id=?",
                &[Value::from(id.clone())],
            )
            .await?
            .is_some();
            if exists {
                exec(
                    &mut tx,
                    "UPDATE source_notes SET instruction=?, book_title=?, author=?, raw=?, source_updated_at=? WHERE id=?",
                    &[
                        opt(n.instruction.as_deref()),
                        opt(n.book_title.as_deref()),
                        opt(n.author.as_deref()),
                        raw,
                        opt(n.source_updated_at.as_deref()),
                        Value::from(id),
                    ],
                )
                .await?;
            } else {
                exec(
                    &mut tx,
                    "INSERT INTO source_notes(id,source,source_id,text,instruction,language_hint,book_title,author,\
                     raw,source_updated_at,fetched_at,status) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                    &[
                        Value::from(id.clone()),
                        Value::from(n.source.clone()),
                        Value::from(n.source_id.clone()),
                        Value::from(n.text.clone()),
                        opt(n.instruction.as_deref()),
                        opt(n.language_hint.as_deref()),
                        opt(n.book_title.as_deref()),
                        opt(n.author.as_deref()),
                        raw,
                        opt(n.source_updated_at.as_deref()),
                        Value::from(now()),
                        Value::from(note_status::PENDING),
                    ],
                )
                .await?;
                log_on(
                    &mut tx,
                    Event {
                        entity: "source_note",
                        entity_id: id,
                        event: "created",
                        old: None,
                        new: Some(note_status::PENDING.into()),
                        detail: None,
                    },
                )
                .await?;
                new += 1;
            }
        }
        tx.commit().await?;
        Ok(new)
    }

    pub async fn get_source_note(&self, id: &str) -> Result<Option<Row_>> {
        let mut c = self.conn.lock().await;
        fetch_one(
            &mut c,
            "SELECT * FROM source_notes WHERE id=?",
            &[Value::from(id)],
        )
        .await
    }

    pub async fn pending_notes(&self, limit: i64) -> Result<Vec<Row_>> {
        self.query(
            "SELECT * FROM source_notes WHERE status='pending' \
             ORDER BY (source='gsheets') DESC, fetched_at, id LIMIT ?",
            &[Value::from(limit)],
        )
        .await
    }

    pub async fn set_note_status(
        &self,
        id: &str,
        status: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        let mut c = self.conn.lock().await;
        set_note_status_on(&mut c, id, status, reason).await
    }

    pub async fn list_notes(&self, status: &str) -> Result<Vec<Row_>> {
        self.query(
            "SELECT * FROM source_notes WHERE status=? ORDER BY fetched_at",
            &[Value::from(status)],
        )
        .await
    }

    /// Unsupported notes become pending again once their language is configured.
    pub async fn requeue_unsupported(&self, supported: &BTreeSet<String>) -> Result<usize> {
        let mut n = 0;
        for r in self.list_notes(note_status::UNSUPPORTED).await? {
            let reason = str_of(&r, "status_reason").unwrap_or_default();
            let lang = reason.strip_prefix("language:").unwrap_or(&reason);
            if supported.contains(lang) {
                let id = str_of(&r, "id").unwrap_or_default();
                self.set_note_status(&id, note_status::PENDING, Some("language now supported"))
                    .await?;
                n += 1;
            }
        }
        Ok(n)
    }

    // ---- cards ----
    pub async fn insert_card(&self, fields: Vec<(&str, Value)>) -> Result<i64> {
        let mut f: Vec<(String, Value)> = fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        encode_json_cols(&mut f);
        let cols: Vec<&str> = CARD_COLS
            .iter()
            .copied()
            .filter(|c| f.iter().any(|(k, _)| k == c))
            .collect();
        let mut vals: Vec<Value> = cols
            .iter()
            .map(|c| {
                f.iter()
                    .rev()
                    .find(|(k, _)| k == c)
                    .map_or(Value::Null, |(_, v)| v.clone())
            })
            .collect();
        let ts = now();
        vals.push(Value::from(ts.clone()));
        vals.push(Value::from(ts));
        let sql = format!(
            "INSERT INTO cards({},created_at,updated_at) VALUES ({},?,?)",
            cols.join(","),
            vec!["?"; cols.len()].join(",")
        );
        let status = f
            .iter()
            .find(|(k, _)| k == "status")
            .and_then(|(_, v)| v.as_str())
            .unwrap_or("generated")
            .to_string();
        let mut c = self.conn.lock().await;
        let mut tx = c.begin().await?;
        let id = sqlx::query_with(AssertSqlSafe(sql), args_of(&vals))
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        log_on(
            &mut tx,
            Event {
                entity: "card",
                entity_id: id.to_string(),
                event: "created",
                old: None,
                new: Some(status),
                detail: None,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    pub async fn update_card(&self, id: i64, fields: Vec<(&str, Value)>) -> Result<()> {
        // later duplicates win, like keyword arguments merged into a dict
        let mut f: Vec<(String, Value)> = Vec::new();
        for (k, v) in fields {
            if let Some(slot) = f.iter_mut().find(|(kk, _)| kk == k) {
                slot.1 = v;
            } else {
                f.push((k.to_string(), v));
            }
        }
        encode_json_cols(&mut f);
        let bad: BTreeSet<&str> = f
            .iter()
            .map(|(k, _)| k.as_str())
            .filter(|k| !CARD_COLS.contains(k))
            .collect();
        if !bad.is_empty() {
            let items: Vec<String> = bad.iter().map(|b| py::repr(b)).collect();
            return Err(StoreError::UnknownFields(format!(
                "{{{}}}",
                items.join(", ")
            )));
        }
        let mut c = self.conn.lock().await;
        let mut tx = c.begin().await?;
        let old = fetch_one(
            &mut tx,
            "SELECT status FROM cards WHERE id=?",
            &[Value::from(id)],
        )
        .await?
        .and_then(|r| str_of(&r, "status"));
        let sets: Vec<String> = f.iter().map(|(k, _)| format!("{k}=?")).collect();
        let mut vals: Vec<Value> = f.iter().map(|(_, v)| v.clone()).collect();
        vals.push(Value::from(now()));
        vals.push(Value::from(id));
        exec(
            &mut tx,
            &format!(
                "UPDATE cards SET {}, updated_at=? WHERE id=?",
                sets.join(",")
            ),
            &vals,
        )
        .await?;
        let get = |k: &str| f.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
        let new_status = get("status");
        let status_changed = match (&new_status, &old) {
            (Some(ns), Some(o)) => ns.as_str() != Some(o.as_str()),
            _ => false,
        };
        if status_changed {
            log_on(
                &mut tx,
                Event {
                    entity: "card",
                    entity_id: id.to_string(),
                    event: "status",
                    old,
                    new: new_status.as_ref().map(py_str),
                    detail: get("error").filter(|v| !v.is_null()).map(|v| py_str(&v)),
                },
            )
            .await?;
        } else {
            let mut edited: Vec<&str> = f.iter().map(|(k, _)| k.as_str()).collect();
            let interesting = edited.iter().any(|k| {
                !["status", "error", "anki_note_id"].contains(k) && !AUDIO_COLS.contains(k)
            });
            if interesting {
                edited.sort_unstable();
                log_on(
                    &mut tx,
                    Event {
                        entity: "card",
                        entity_id: id.to_string(),
                        event: "edited",
                        old: None,
                        new: None,
                        detail: Some(edited.join(",")),
                    },
                )
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_card(&self, id: i64) -> Result<Option<Row_>> {
        let mut c = self.conn.lock().await;
        fetch_one(&mut c, "SELECT * FROM cards WHERE id=?", &[Value::from(id)]).await
    }

    pub async fn list_cards(
        &self,
        status: Option<&str>,
        language: Option<&str>,
    ) -> Result<Vec<Row_>> {
        let mut q = String::from("SELECT * FROM cards WHERE 1=1");
        let mut args = Vec::new();
        if let Some(s) = status.filter(|s| !s.is_empty()) {
            q += " AND status=?";
            args.push(Value::from(s));
        }
        if let Some(l) = language.filter(|s| !s.is_empty()) {
            q += " AND language=?";
            args.push(Value::from(l));
        }
        q += " ORDER BY language, id";
        self.query(&q, &args).await
    }

    /// Forms used per lemma, from approved/sent/exported cards.
    pub async fn forms_used(&self, language: &str, expression: &str) -> Result<Vec<String>> {
        let rows = self
            .query(
                "SELECT expression, form_used FROM cards WHERE language=? AND status IN ('approved','sent','exported')",
                &[Value::from(language)],
            )
            .await?;
        Ok(matching(&rows, expression, "form_used"))
    }

    pub async fn meanings_used(&self, language: &str, expression: &str) -> Result<Vec<String>> {
        let rows = self
            .query(
                "SELECT expression, meaning_gloss_ru FROM cards WHERE language=? AND status!='rejected'",
                &[Value::from(language)],
            )
            .await?;
        Ok(matching(&rows, expression, "meaning_gloss_ru"))
    }

    pub async fn is_known(
        &self,
        language: &str,
        expression: &str,
        exclude_card: Option<i64>,
    ) -> Result<bool> {
        let rows = self
            .query(
                "SELECT id, expression FROM cards WHERE language=? AND status IN ('approved','sent','exported')",
                &[Value::from(language)],
            )
            .await?;
        let key = normalize(expression);
        Ok(rows.iter().any(|r| {
            normalize(r.get("expression").and_then(Value::as_str).unwrap_or("")) == key
                && r.get("id").and_then(Value::as_i64) != exclude_card
        }))
    }

    /// Update deck for cards not yet in Anki (generated, approved, failed). Sent/exported are untouched.
    pub async fn update_unsent_deck(&self, language: &str, deck: Option<&str>) -> Result<u64> {
        self.execute(
            "UPDATE cards SET deck=?, updated_at=? WHERE language=? AND status IN ('generated','approved','failed')",
            &[opt(deck), Value::from(now()), Value::from(language)],
        )
        .await
    }

    // ---- user settings (ADR 0001) ----
    pub async fn get_settings(&self) -> Result<Map<String, Value>> {
        let rows = self.query("SELECT key, value FROM settings", &[]).await?;
        let mut m = Map::new();
        for r in rows {
            if let (Some(k), Some(v)) = (str_of(&r, "key"), str_of(&r, "value")) {
                m.insert(k, serde_json::from_str(&v).unwrap_or(Value::Null));
            }
        }
        Ok(m)
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<Value>> {
        let mut c = self.conn.lock().await;
        get_setting_on(&mut c, key).await
    }

    pub async fn set_setting(&self, key: &str, value: &Value) -> Result<()> {
        let mut c = self.conn.lock().await;
        let mut tx = c.begin().await?;
        let old = get_setting_on(&mut tx, key).await?;
        let encoded = py::json_dumps(value, false);
        exec(
            &mut tx,
            "INSERT INTO settings(key,value,updated_at) VALUES (?,?,?) \
             ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            &[
                Value::from(key),
                Value::from(encoded.clone()),
                Value::from(now()),
            ],
        )
        .await?;
        log_on(
            &mut tx,
            Event {
                entity: "setting",
                entity_id: key.into(),
                event: "updated",
                old: old.map(|o| py::json_dumps(&o, false)),
                new: Some(encoded),
                detail: None,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_setting(&self, key: &str) -> Result<bool> {
        let mut c = self.conn.lock().await;
        let mut tx = c.begin().await?;
        let Some(old) = get_setting_on(&mut tx, key).await? else {
            return Ok(false);
        };
        exec(
            &mut tx,
            "DELETE FROM settings WHERE key=?",
            &[Value::from(key)],
        )
        .await?;
        log_on(
            &mut tx,
            Event {
                entity: "setting",
                entity_id: key.into(),
                event: "reset",
                old: Some(py::json_dumps(&old, false)),
                new: None,
                detail: None,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}

/// Python `str(x)` for a scalar value written to the events log.
pub fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        other => other.to_string(),
    }
}

fn matching(rows: &[Row_], expression: &str, col: &str) -> Vec<String> {
    let key = normalize(expression);
    let set: BTreeSet<String> = rows
        .iter()
        .filter(|r| normalize(r.get("expression").and_then(Value::as_str).unwrap_or("")) == key)
        .filter_map(|r| str_of(r, col).filter(|s| !s.is_empty()))
        .collect();
    set.into_iter().collect()
}

async fn get_sync_state_on(c: &mut SqliteConnection, source: &str) -> Result<Row_> {
    Ok(fetch_one(
        c,
        "SELECT * FROM sync_state WHERE source=?",
        &[Value::from(source)],
    )
    .await?
    .unwrap_or_else(|| {
        let mut m = Map::new();
        m.insert("source".into(), Value::from(source));
        m.insert("updated_after".into(), Value::Null);
        m.insert("last_run_at".into(), Value::Null);
        m
    }))
}

async fn set_note_status_on(
    c: &mut SqliteConnection,
    id: &str,
    status: &str,
    reason: Option<&str>,
) -> Result<()> {
    let mut tx = c.begin().await?;
    let old = fetch_one(
        &mut tx,
        "SELECT status FROM source_notes WHERE id=?",
        &[Value::from(id)],
    )
    .await?
    .and_then(|r| str_of(&r, "status"));
    exec(
        &mut tx,
        "UPDATE source_notes SET status=?, status_reason=? WHERE id=?",
        &[Value::from(status), opt(reason), Value::from(id)],
    )
    .await?;
    log_on(
        &mut tx,
        Event {
            entity: "source_note",
            entity_id: id.into(),
            event: "status",
            old,
            new: Some(status.into()),
            detail: reason.map(str::to_string),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn get_setting_on(c: &mut SqliteConnection, key: &str) -> Result<Option<Value>> {
    Ok(fetch_one(
        c,
        "SELECT value FROM settings WHERE key=?",
        &[Value::from(key)],
    )
    .await?
    .and_then(|r| str_of(&r, "value"))
    .map(|v| serde_json::from_str(&v).unwrap_or(Value::Null)))
}
