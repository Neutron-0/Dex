//! SQLite Database Persistence Layer
//!
//! Provides durable, ACID-compliant storage for:
//! - Key-Value store (settings, onboarding, privacy, active model, personalization)
//! - Execution run history and final summaries
//! - Semantic memory facts

use crate::engine::{ExecutionStatus, ExecutionSummary};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

static SHARED_DATABASE: OnceLock<Mutex<Option<Arc<Database>>>> = OnceLock::new();

pub struct Database {
    conn: Mutex<Connection>,
    pub db_path: PathBuf,
}

impl Database {
    /// Open or create SQLite database at specified path
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let db_path = path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let conn = Connection::open(&db_path).map_err(|e| format!("Failed to open SQLite database: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
            db_path,
        };
        db.init_schema()?;
        Ok(db)
    }

    /// Default database location in user data directory: %APPDATA%/Dex/dex.db
    pub fn default_path() -> PathBuf {
        dirs::data_dir()
            .map(|p| p.join("Dex").join("dex.db"))
            .unwrap_or_else(|| PathBuf::from("dex.db"))
    }

    /// Open database at default system path
    pub fn open_default() -> Result<Self, String> {
        Self::new(Self::default_path())
    }

    /// Returns a process-wide shared SQLite `Database` handle at the default path.
    /// A failed first open is NOT cached forever: it is retried on the next
    /// call (transient AV lock / disk hiccup at startup used to disable all
    /// persistence silently for the life of the process).
    pub fn shared() -> Option<Arc<Self>> {
        let cell = SHARED_DATABASE.get_or_init(|| Mutex::new(None));
        let mut slot = cell.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Self::open_default().ok().map(Arc::new);
        }
        slot.clone()
    }

    /// In-memory database instance for isolated unit tests
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("Failed to open in-memory SQLite: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        // Configure WAL mode, synchronous normal, and busy timeout for resilient concurrent access
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;"
        );

        // 1. Generic Key-Value table for serialized configs
        conn.execute(
            "CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );",
            [],
        ).map_err(|e| format!("Failed to create kv_store table: {e}"))?;

        // 2. Execution History table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS execution_history (
                id TEXT PRIMARY KEY,
                goal TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL,
                duration_ms INTEGER,
                step_count INTEGER NOT NULL,
                has_error INTEGER NOT NULL,
                final_answer TEXT
            );",
            [],
        ).map_err(|e| format!("Failed to create execution_history table: {e}"))?;

        // 3. Semantic Memory table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS memories (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );",
            [],
        ).map_err(|e| format!("Failed to create memories table: {e}"))?;

        // Long-run health: indexes for the time-ordered reads the UI performs,
        // and a retention cap so execution history cannot grow without bound
        // for years-long installs (old rows carry no user value).
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_execution_history_created
                 ON execution_history(created_at_ms DESC);
             CREATE INDEX IF NOT EXISTS idx_memories_created
                 ON memories(created_at_ms DESC);
             DELETE FROM execution_history
              WHERE id NOT IN (
                  SELECT id FROM execution_history
                   ORDER BY created_at_ms DESC LIMIT 1000
              );",
        ).map_err(|e| format!("Failed to create indexes / prune history: {e}"))?;

        Ok(())
    }

    // ==========================================
    // KEY-VALUE STORE METHODS
    // ==========================================

    pub fn get_kv(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT value FROM kv_store WHERE key = ?1;",
            params![key],
            |row| row.get(0),
        ).optional().ok().flatten()
    }

    pub fn set_kv(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO kv_store (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at;",
            params![key, value, now],
        ).map_err(|e| format!("Failed to set kv '{key}': {e}"))?;
        Ok(())
    }

    pub fn delete_kv(&self, key: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM kv_store WHERE key = ?1;", params![key])
            .map_err(|e| format!("Failed to delete kv '{key}': {e}"))?;
        Ok(())
    }

    // ==========================================
    // EXECUTION HISTORY METHODS
    // ==========================================

    pub fn save_execution(&self, summary: &ExecutionSummary, final_answer: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let status_str = match summary.status {
            ExecutionStatus::Idle => "idle",
            ExecutionStatus::Received => "received",
            ExecutionStatus::Understanding => "understanding",
            ExecutionStatus::Planning => "planning",
            ExecutionStatus::Executing => "executing",
            ExecutionStatus::WaitingApproval => "waiting_approval",
            ExecutionStatus::Observing => "observing",
            ExecutionStatus::Deciding => "deciding",
            ExecutionStatus::Verifying => "verifying",
            ExecutionStatus::Recovering => "recovering",
            ExecutionStatus::Replanning => "replanning",
            ExecutionStatus::Paused => "paused",
            ExecutionStatus::Completed => "completed",
            ExecutionStatus::Failed => "failed",
            ExecutionStatus::Cancelled => "cancelled",
        };

        conn.execute(
            "INSERT INTO execution_history (id, goal, status, created_at_ms, duration_ms, step_count, has_error, final_answer)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                duration_ms = excluded.duration_ms,
                step_count = excluded.step_count,
                has_error = excluded.has_error,
                final_answer = excluded.final_answer;",
            params![
                summary.id,
                summary.goal,
                status_str,
                summary.created_at_ms as i64,
                summary.duration_ms.map(|d| d as i64),
                summary.step_count as i64,
                if summary.has_error { 1 } else { 0 },
                final_answer,
            ],
        ).map_err(|e| format!("Failed to save execution summary: {e}"))?;

        // Retention during long runs (init_schema only prunes at open).
        conn.execute(
            "DELETE FROM execution_history
              WHERE id NOT IN (
                  SELECT id FROM execution_history
                   ORDER BY created_at_ms DESC LIMIT 1000
              );",
            [],
        )
        .map_err(|e| format!("Failed to prune execution history: {e}"))?;

        Ok(())
    }

    pub fn get_execution_history(&self, limit: usize) -> Result<Vec<ExecutionSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, goal, status, created_at_ms, duration_ms, step_count, has_error
             FROM execution_history
             ORDER BY created_at_ms DESC
             LIMIT ?1;",
        ).map_err(|e| format!("Failed to prepare history query: {e}"))?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            let status_str: String = row.get(2)?;
            let status = match status_str.as_str() {
                "idle" => ExecutionStatus::Idle,
                "received" => ExecutionStatus::Received,
                "understanding" => ExecutionStatus::Understanding,
                "planning" => ExecutionStatus::Planning,
                "executing" => ExecutionStatus::Executing,
                "waiting_approval" => ExecutionStatus::WaitingApproval,
                "observing" => ExecutionStatus::Observing,
                "deciding" => ExecutionStatus::Deciding,
                "verifying" => ExecutionStatus::Verifying,
                "recovering" => ExecutionStatus::Recovering,
                "replanning" => ExecutionStatus::Replanning,
                "paused" => ExecutionStatus::Paused,
                "failed" => ExecutionStatus::Failed,
                "cancelled" => ExecutionStatus::Cancelled,
                _ => ExecutionStatus::Completed,
            };

            let created_at_i64: i64 = row.get(3)?;
            let duration_i64: Option<i64> = row.get(4)?;
            let step_count_i64: i64 = row.get(5)?;
            let has_error_i32: i32 = row.get(6)?;

            Ok(ExecutionSummary {
                id: row.get(0)?,
                goal: row.get(1)?,
                status,
                created_at_ms: created_at_i64 as u64,
                duration_ms: duration_i64.map(|d| d as u64),
                step_count: step_count_i64 as usize,
                has_error: has_error_i32 != 0,
                dry_run: false, // not persisted in history rows (pre-dry-run schema)
            })
        }).map_err(|e| format!("Failed to query execution history: {e}"))?;

        let mut list = Vec::new();
        for summary in rows.flatten() {
            list.push(summary);
        }
        Ok(list)
    }

    // ==========================================
    // SEMANTIC MEMORY METHODS
    // ==========================================

    pub fn get_memory(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT value FROM memories WHERE key = ?1;",
            params![key],
            |row| row.get(0),
        ).optional().ok().flatten()
    }

    pub fn set_memory(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "INSERT INTO memories (key, value, created_at_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, created_at_ms = excluded.created_at_ms;",
            params![key, value, now],
        ).map_err(|e| format!("Failed to set memory '{key}': {e}"))?;
        Ok(())
    }

    pub fn delete_memory(&self, key: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let rows = conn.execute("DELETE FROM memories WHERE key = ?1;", params![key])
            .map_err(|e| format!("Failed to delete memory '{key}': {e}"))?;
        Ok(rows > 0)
    }

    pub fn list_memories(&self) -> Vec<(String, String)> {
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };
        let mut stmt = match conn.prepare("SELECT key, value FROM memories ORDER BY created_at_ms DESC;") {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };

        let rows = match stmt.query_map([], |row| {
            let k: String = row.get(0)?;
            let v: String = row.get(1)?;
            Ok((k, v))
        }) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };

        rows.flatten().collect()
    }

    /// Everything a user can export, in one snapshot. Settings are included as
    /// raw JSON — the command layer redacts credentials before writing.
    pub fn export_snapshot(&self) -> Result<ExportSnapshot, String> {
        let kv = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let mut stmt = conn
                .prepare("SELECT key, value FROM kv_store ORDER BY key;")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
                .map_err(|e| e.to_string())?;
            rows.flatten().collect::<Vec<_>>()
        };
        Ok(ExportSnapshot {
            executions: self.get_execution_history(1000).unwrap_or_default(),
            memories: self.list_memories(),
            kv,
            exported_at: chrono::Local::now().to_rfc3339(),
        })
    }

    /// Remove local history and memory. When `include_settings` is true the
    /// whole key-value store is cleared too (including the encrypted API key),
    /// which is the "delete everything" path.
    pub fn clear_user_data(&self, include_settings: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "DELETE FROM execution_history;
             DELETE FROM memories;",
        )
        .map_err(|e| e.to_string())?;
        if include_settings {
            conn.execute("DELETE FROM kv_store;", [])
                .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM kv_store WHERE key NOT IN
                    ('app_settings','privacy_policy','onboarding_status','personalization_profile','active_model_id');",
                [],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Serializable export bundle returned by `Database::export_snapshot`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportSnapshot {
    pub exported_at: String,
    pub kv: Vec<(String, String)>,
    pub executions: Vec<ExecutionSummary>,
    pub memories: Vec<(String, String)>,
}