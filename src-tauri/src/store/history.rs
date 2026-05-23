use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::PathBuf;

const MAX_ENTRIES: i64 = 50;

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    /// ISO-8601 UTC, sortowalne i czytelne dla user (UI konwertuje na local).
    pub timestamp: String,
    pub raw_text: String,
    pub processed_text: String,
    pub mode: String,
    pub model: String,
    pub audio_seconds: f32,
    pub compute_seconds: f32,
}

pub struct HistoryStore {
    /// SQLite connection. parking_lot::Mutex bo Connection nie jest Sync (Connection: Send ale !Sync).
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn open() -> Result<Self> {
        let path = history_db_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)
            .with_context(|| format!("open SQLite at {}", path.display()))?;

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS transcriptions (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp       TEXT    NOT NULL,
                raw_text        TEXT    NOT NULL,
                processed_text  TEXT    NOT NULL,
                mode            TEXT    NOT NULL,
                model           TEXT    NOT NULL,
                audio_seconds   REAL    NOT NULL,
                compute_seconds REAL    NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_transcriptions_ts
                ON transcriptions (timestamp DESC);
            "#,
        )
        .context("init schema")?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn insert(
        &self,
        raw_text: &str,
        processed_text: &str,
        mode: &str,
        model: &str,
        audio_seconds: f32,
        compute_seconds: f32,
    ) -> Result<i64> {
        let ts: DateTime<Utc> = Utc::now();
        let ts_str = ts.to_rfc3339();

        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO transcriptions
                (timestamp, raw_text, processed_text, mode, model, audio_seconds, compute_seconds)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                ts_str,
                raw_text,
                processed_text,
                mode,
                model,
                audio_seconds,
                compute_seconds,
            ],
        )
        .context("insert transcription")?;

        let id = conn.last_insert_rowid();

        // Cap: zostaw tylko MAX_ENTRIES najnowszych.
        conn.execute(
            "DELETE FROM transcriptions
             WHERE id NOT IN (
                 SELECT id FROM transcriptions
                 ORDER BY id DESC
                 LIMIT ?1
             )",
            params![MAX_ENTRIES],
        )
        .context("cap to MAX_ENTRIES")?;

        Ok(id)
    }

    pub fn list(&self, limit: i64) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, raw_text, processed_text, mode, model, audio_seconds, compute_seconds
             FROM transcriptions
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit], row_to_entry)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn search(&self, query: &str, limit: i64) -> Result<Vec<HistoryEntry>> {
        let pattern = format!("%{}%", query);
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, raw_text, processed_text, mode, model, audio_seconds, compute_seconds
             FROM transcriptions
             WHERE raw_text LIKE ?1 COLLATE NOCASE OR processed_text LIKE ?1 COLLATE NOCASE
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![pattern, limit], row_to_entry)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete(&self, id: i64) -> Result<usize> {
        let conn = self.conn.lock();
        let n = conn.execute("DELETE FROM transcriptions WHERE id = ?1", params![id])?;
        Ok(n)
    }

    pub fn clear(&self) -> Result<usize> {
        let conn = self.conn.lock();
        let n = conn.execute("DELETE FROM transcriptions", params![])?;
        Ok(n)
    }
}

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        raw_text: row.get(2)?,
        processed_text: row.get(3)?,
        mode: row.get(4)?,
        model: row.get(5)?,
        audio_seconds: row.get::<_, f64>(6)? as f32,
        compute_seconds: row.get::<_, f64>(7)? as f32,
    })
}

fn history_db_path() -> Result<PathBuf> {
    let appdata = dirs::data_dir().context("dirs::data_dir() returned None")?;
    Ok(appdata.join("Dyktator").join("history.db"))
}
