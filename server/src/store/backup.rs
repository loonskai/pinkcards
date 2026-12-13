//! Consistent database copies before Sync, Push and Export; rotation; restore (`store/backup.py`).
//!
//! Python used SQLite's online backup API. sqlx does not expose it, so the copy is made with
//! `VACUUM INTO`, which also produces a transactionally consistent snapshot (never a raw file copy).

use std::path::{Path, PathBuf};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use super::{Result, StoreError};

pub const PREFIX: &str = "anki-cloze-";

pub async fn make_backup(
    db_path: &Path,
    backup_dir: &Path,
    keep: usize,
    reason: &str,
) -> Result<PathBuf> {
    std::fs::create_dir_all(backup_dir)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%6f");
    let dest = backup_dir.join(format!("{PREFIX}{stamp}-{reason}.db"));
    let opts = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true);
    let mut src = SqliteConnection::connect_with(&opts).await?;
    let r = sqlx::query("VACUUM INTO ?")
        .bind(dest.to_string_lossy().into_owned())
        .execute(&mut src)
        .await;
    let _ = src.close().await;
    r?;
    rotate(backup_dir, keep)?;
    Ok(dest)
}

pub fn rotate(backup_dir: &Path, keep: usize) -> Result<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(backup_dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(".db"))
        })
        .collect();
    files.sort();
    let n = files.len().saturating_sub(keep);
    for old in &files[..n] {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

/// Backs up the current DB first, then swaps in the chosen file.
pub async fn restore_backup(
    db_path: &Path,
    backup_dir: &Path,
    backup_file: &Path,
    keep: usize,
) -> Result<Option<PathBuf>> {
    {
        let opts = SqliteConnectOptions::new()
            .filename(backup_file)
            .read_only(true);
        let mut chk = SqliteConnection::connect_with(&opts).await?;
        let r = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sqlite_master")
            .fetch_one(&mut chk)
            .await;
        let _ = chk.close().await;
        r?;
    }
    let pre = if db_path.exists() {
        Some(make_backup(db_path, backup_dir, keep, "pre-restore").await?)
    } else {
        None
    };
    for ext in ["-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{ext}", db_path.display()));
        match std::fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(StoreError::Io(e)),
        }
    }
    std::fs::copy(backup_file, db_path)?;
    Ok(pre)
}
