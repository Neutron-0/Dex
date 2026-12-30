//! SQLite Database Persistence Layer
//!
//! Provides durable, ACID-compliant storage for:
//! - Key-Value store (settings, onboarding, privacy, active model, personalization)
//! - Execution run history and final summaries
//! - Semantic memory facts

use crate::engine::{Execution, ExecutionStatus, ExecutionStep, ExecutionSummary};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

static SHARED_DATABASE: OnceLock<Mutex<Option<Arc<Database>>>> = OnceLock::new();

pub struct Database {
    conn: Mutex<Connection>,
    pub db_path: PathBuf,
}

/// Parse a persisted status string. Unknown values (legacy/corrupt) map to
/// Completed — history rows are only written at finalize, so anything
/// unrecognized is treated as a finished run rather than a live one.
fn status_from_str(s: &str) -> ExecutionStatus {
    match s {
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
    }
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

        // Migrations for older installs: steps_json persists the full step
        // list so History can replay a run after a restart (previously only
        // the summary was stored and get_execution returned None post-
        // restart); dry_run was likewise never persisted in history rows.
        {
            let existing: Vec<String> = {
                let mut stmt = conn
                    .prepare("PRAGMA table_info(execution_history)")
                    .map_err(|e| format!("Failed to inspect execution_history schema: {e}"))?;
                let mut rows = stmt
                    .query([])
                    .map_err(|e| format!("Failed to inspect execution_history schema: {e}"))?;
                let mut names = Vec::new();
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    names.push(row.get::<_, String>(1).map_err(|e| e.to_string())?);
                }
                names
            };
            if !existing.iter().any(|c| c == "steps_json") {
                conn.execute(
                    "ALTER TABLE execution_history ADD COLUMN steps_json TEXT",
                    [],
                )
                .map_err(|e| format!("Failed to add steps_json column: {e}"))?;
            }
            if !existing.iter().any(|c| c == "dry_run") {
                conn.execute(
                    "ALTER TABLE execution_history ADD COLUMN dry_run INTEGER NOT NULL DEFAULT 0",
                    [],
                )
                .map_err(|e| format!("Failed to add dry_run column: {e}"))?;
            }
        }

        // 3. Semantic Memory table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS memories (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );",
            [],
        ).map_err(|e| format!("Failed to create memories table: {e}"))?;

        // 4. Conversations & Messages tables
        conn.execute(
            "CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                pinned INTEGER NOT NULL DEFAULT 0,
                archived INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );",
            [],
        ).map_err(|e| format!("Failed to create conversations table: {e}"))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS conversation_messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                timestamp_ms INTEGER NOT NULL,
                execution_id TEXT,
                status TEXT,
                steps_json TEXT,
                FOREIGN KEY (conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
            );",
            [],
        ).map_err(|e| format!("Failed to create conversation_messages table: {e}"))?;

        // Long-run health: indexes for the time-ordered reads the UI performs,
        // and a retention cap so execution history cannot grow without bound
        // for years-long installs (old rows carry no user value).
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_execution_history_created
                 ON execution_history(created_at_ms DESC);
             CREATE INDEX IF NOT EXISTS idx_memories_created
                 ON memories(created_at_ms DESC);
             CREATE INDEX IF NOT EXISTS idx_conversations_updated
                 ON conversations(pinned DESC, updated_at_ms DESC);
             CREATE INDEX IF NOT EXISTS idx_conv_messages_conv
                 ON conversation_messages(conversation_id, timestamp_ms ASC);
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

    pub fn save_execution(
        &self,
        summary: &ExecutionSummary,
        final_answer: Option<&str>,
        steps_json: Option<&str>,
    ) -> Result<(), String> {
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
            "INSERT INTO execution_history (id, goal, status, created_at_ms, duration_ms, step_count, has_error, final_answer, steps_json, dry_run)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                duration_ms = excluded.duration_ms,
                step_count = excluded.step_count,
                has_error = excluded.has_error,
                final_answer = excluded.final_answer,
                steps_json = excluded.steps_json,
                dry_run = excluded.dry_run;",
            params![
                summary.id,
                summary.goal,
                status_str,
                summary.created_at_ms as i64,
                summary.duration_ms.map(|d| d as i64),
                summary.step_count as i64,
                if summary.has_error { 1 } else { 0 },
                final_answer,
                steps_json,
                if summary.dry_run { 1 } else { 0 },
            ],
        ).map_err(|e| format!("Failed to save execution summary: {e}"))?;

        // Retention during long runs: prune periodically instead of scanning
        // and deleting on every single execution status write.
        static SAVE_PRUNE_TICK: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        if SAVE_PRUNE_TICK
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .is_multiple_of(25)
        {
            conn.execute(
                "DELETE FROM execution_history
                  WHERE id NOT IN (
                      SELECT id FROM execution_history
                       ORDER BY created_at_ms DESC LIMIT 1000
                  );",
                [],
            )
            .map_err(|e| format!("Failed to prune execution history: {e}"))?;
        }

        Ok(())
    }

    pub fn get_execution_history(&self, limit: usize) -> Result<Vec<ExecutionSummary>, String> {
        // Clamp: `usize` cast to i64 turns usize::MAX into -1, which SQLite
        // treats as "no LIMIT" and returns the entire table.
        let limit = limit.clamp(1, 1_000);
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, goal, status, created_at_ms, duration_ms, step_count, has_error, dry_run
             FROM execution_history
             ORDER BY created_at_ms DESC
             LIMIT ?1;",
        ).map_err(|e| format!("Failed to prepare history query: {e}"))?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            let status_str: String = row.get(2)?;
            let status = status_from_str(&status_str);

            let created_at_i64: i64 = row.get(3)?;
            let duration_i64: Option<i64> = row.get(4)?;
            let step_count_i64: i64 = row.get(5)?;
            let has_error_i32: i32 = row.get(6)?;
            let dry_run_i32: i32 = row.get(7)?;

            Ok(ExecutionSummary {
                id: row.get(0)?,
                goal: row.get(1)?,
                status,
                created_at_ms: created_at_i64 as u64,
                duration_ms: duration_i64.map(|d| d as u64),
                step_count: step_count_i64 as usize,
                has_error: has_error_i32 != 0,
                dry_run: dry_run_i32 != 0,
            })
        }).map_err(|e| format!("Failed to query execution history: {e}"))?;

        let mut list = Vec::new();
        for summary in rows.flatten() {
            list.push(summary);
        }
        Ok(list)
    }

    /// Reconstruct a full execution record from history (post-restart
    /// replay). Steps come from the persisted steps_json (empty for rows
    /// saved before that column existed); payloads are never persisted, so
    /// the payload store starts empty. Returns None for unknown ids and
    /// for unreadable/corrupt rows rather than failing the IPC call.
    pub fn get_execution_record(&self, execution_id: &str) -> Option<Execution> {
        let conn = self.conn.lock().ok()?;
        let row = conn
            .query_row(
                "SELECT id, goal, status, created_at_ms, duration_ms, final_answer, steps_json, dry_run
                 FROM execution_history WHERE id = ?1;",
                params![execution_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()
            .ok()??;

        let (id, goal, status_str, created_ms, duration_ms, final_answer, steps_json, dry_run) = row;
        let steps: Vec<ExecutionStep> = steps_json
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok())
            .unwrap_or_default();

        let mut exec = Execution::new(id, goal);
        exec.status = status_from_str(&status_str);
        exec.created_at_ms = created_ms as u64;
        // Saturating: a corrupt/negative duration in a legacy row must not
        // wrap (release) or panic (debug) timestamp reconstruction.
        exec.updated_at_ms = (created_ms as u64)
            .saturating_add(duration_ms.unwrap_or(0).max(0) as u64);
        exec.steps = steps;
        exec.final_answer = final_answer;
        exec.dry_run = dry_run != 0;
        Some(exec)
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
             DELETE FROM memories;
             DELETE FROM conversation_messages;
             DELETE FROM conversations;",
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
        // Reclaim the deleted pages from the WAL/main file instead of
        // leaving wiped content recoverable in freelist/WAL frames.
        // Best-effort: rows are logically gone either way.
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;");
        Ok(())
    }

    // ==========================================
    // CONVERSATION PERSISTENCE METHODS
    // ==========================================

    pub fn list_conversations(&self, include_archived: bool) -> Result<Vec<ConversationRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let sql = if include_archived {
            "SELECT c.id, c.title, c.pinned, c.archived, c.created_at_ms, c.updated_at_ms,
                    (SELECT COUNT(*) FROM conversation_messages m WHERE m.conversation_id = c.id),
                    (SELECT m.content FROM conversation_messages m WHERE m.conversation_id = c.id ORDER BY m.timestamp_ms DESC LIMIT 1)
             FROM conversations c
             ORDER BY c.pinned DESC, c.updated_at_ms DESC
             LIMIT 200"
        } else {
            "SELECT c.id, c.title, c.pinned, c.archived, c.created_at_ms, c.updated_at_ms,
                    (SELECT COUNT(*) FROM conversation_messages m WHERE m.conversation_id = c.id),
                    (SELECT m.content FROM conversation_messages m WHERE m.conversation_id = c.id ORDER BY m.timestamp_ms DESC LIMIT 1)
             FROM conversations c
             WHERE c.archived = 0
             ORDER BY c.pinned DESC, c.updated_at_ms DESC
             LIMIT 200"
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let preview: Option<String> = row.get(7)?;
                let trimmed_preview = preview.map(|p| {
                    let s = p.trim();
                    if s.chars().count() > 100 {
                        format!("{}…", s.chars().take(100).collect::<String>())
                    } else {
                        s.to_string()
                    }
                });
                Ok(ConversationRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    pinned: row.get::<_, i64>(2)? != 0,
                    archived: row.get::<_, i64>(3)? != 0,
                    created_at_ms: row.get(4)?,
                    updated_at_ms: row.get(5)?,
                    message_count: row.get::<_, i64>(6)? as usize,
                    preview: trimmed_preview,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn create_conversation(
        &self,
        id: &str,
        title: &str,
        now_ms: i64,
    ) -> Result<ConversationRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let clean_title = if title.trim().is_empty() {
            "New conversation".to_string()
        } else {
            title.trim().chars().take(120).collect()
        };
        conn.execute(
            "INSERT INTO conversations (id, title, pinned, archived, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, 0, 0, ?3, ?3)",
            params![id, clean_title, now_ms],
        )
        .map_err(|e| format!("Failed to create conversation: {e}"))?;
        Ok(ConversationRecord {
            id: id.to_string(),
            title: clean_title,
            pinned: false,
            archived: false,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
            message_count: 0,
            preview: None,
        })
    }

    pub fn get_conversation(&self, id: &str) -> Result<Option<ConversationWithMessages>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let conv = conn
            .query_row(
                "SELECT id, title, pinned, archived, created_at_ms, updated_at_ms
                 FROM conversations WHERE id = ?1",
                params![id],
                |row| {
                    Ok(ConversationRecord {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        pinned: row.get::<_, i64>(2)? != 0,
                        archived: row.get::<_, i64>(3)? != 0,
                        created_at_ms: row.get(4)?,
                        updated_at_ms: row.get(5)?,
                        message_count: 0,
                        preview: None,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some(mut conversation) = conv else {
            return Ok(None);
        };

        let mut stmt = conn
            .prepare(
                "SELECT id, conversation_id, role, content, timestamp_ms, execution_id, status, steps_json
                 FROM conversation_messages
                 WHERE conversation_id = ?1
                 ORDER BY timestamp_ms ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![id], |row| {
                Ok(ConversationMessageRecord {
                    id: row.get(0)?,
                    conversation_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    timestamp_ms: row.get(4)?,
                    execution_id: row.get(5)?,
                    status: row.get(6)?,
                    steps_json: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut messages = Vec::new();
        for r in rows {
            messages.push(r.map_err(|e| e.to_string())?);
        }
        conversation.message_count = messages.len();
        conversation.preview = messages.last().map(|m| m.content.chars().take(100).collect());

        Ok(Some(ConversationWithMessages {
            conversation,
            messages,
        }))
    }

    pub fn rename_conversation(&self, id: &str, title: &str, now_ms: i64) -> Result<(), String> {
        let clean = title.trim();
        if clean.is_empty() {
            return Err("Conversation title cannot be empty".to_string());
        }
        let truncated: String = clean.chars().take(120).collect();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE conversations SET title = ?1, updated_at_ms = ?2 WHERE id = ?3",
                params![truncated, now_ms, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err(format!("Conversation '{id}' not found"));
        }
        Ok(())
    }

    pub fn set_conversation_pinned(&self, id: &str, pinned: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE conversations SET pinned = ?1 WHERE id = ?2",
                params![if pinned { 1 } else { 0 }, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err(format!("Conversation '{id}' not found"));
        }
        Ok(())
    }

    pub fn set_conversation_archived(&self, id: &str, archived: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE conversations SET archived = ?1 WHERE id = ?2",
                params![if archived { 1 } else { 0 }, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err(format!("Conversation '{id}' not found"));
        }
        Ok(())
    }

    pub fn delete_conversation(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM conversations WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_conversation_message(&self, msg: &ConversationMessageRecord) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO conversation_messages
                (id, conversation_id, role, content, timestamp_ms, execution_id, status, steps_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                content = excluded.content,
                status = excluded.status,
                steps_json = excluded.steps_json,
                execution_id = excluded.execution_id",
            params![
                msg.id,
                msg.conversation_id,
                msg.role,
                msg.content,
                msg.timestamp_ms,
                msg.execution_id,
                msg.status,
                msg.steps_json,
            ],
        )
        .map_err(|e| format!("Failed to save conversation message: {e}"))?;
        conn.execute(
            "UPDATE conversations SET updated_at_ms = MAX(updated_at_ms, ?1) WHERE id = ?2",
            params![msg.timestamp_ms, msg.conversation_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversationRecord {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub archived: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub message_count: usize,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversationMessageRecord {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub timestamp_ms: i64,
    pub execution_id: Option<String>,
    pub status: Option<String>,
    pub steps_json: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConversationWithMessages {
    pub conversation: ConversationRecord,
    pub messages: Vec<ConversationMessageRecord>,
}

/// Serializable export bundle returned by `Database::export_snapshot`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportSnapshot {
    pub exported_at: String,
    pub kv: Vec<(String, String)>,
    pub executions: Vec<ExecutionSummary>,
    pub memories: Vec<(String, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dex_db_test_{}_{}_{}.db",
            tag,
            std::process::id(),
            chrono::Utc::now().timestamp_millis()
        ))
    }

    fn sample_summary(dry_run: bool) -> ExecutionSummary {
        ExecutionSummary {
            id: "exec_roundtrip".to_string(),
            goal: "open notepad and type".to_string(),
            status: ExecutionStatus::Completed,
            created_at_ms: 1700000000000,
            duration_ms: Some(250),
            step_count: 1,
            has_error: false,
            dry_run,
        }
    }

    #[test]
    fn steps_and_dry_run_round_trip_after_reopen() {
        let path = temp_db_path("roundtrip");
        let step = ExecutionStep::new(
            "step_1".to_string(),
            1,
            1,
            "Launch notepad".to_string(),
            "thought".to_string(),
            Some("launch_app".to_string()),
            Some(serde_json::json!({ "app_name": "notepad" })),
            false,
        );
        let steps_json = serde_json::to_string(&[step]).unwrap();

        {
            let db = Database::new(&path).unwrap();
            db.save_execution(&sample_summary(true), Some("done"), Some(&steps_json))
                .unwrap();
        } // close before reopen

        let db = Database::new(&path).unwrap();
        let record = db
            .get_execution_record("exec_roundtrip")
            .expect("record must survive reopen");
        assert_eq!(record.goal, "open notepad and type");
        assert_eq!(record.status, ExecutionStatus::Completed);
        assert!(record.dry_run, "dry_run must persist");
        assert_eq!(record.final_answer.as_deref(), Some("done"));
        assert_eq!(record.steps.len(), 1);
        assert_eq!(record.steps[0].intent, "Launch notepad");
        assert_eq!(
            record.steps[0].tool_name.as_deref(),
            Some("launch_app")
        );
        assert!(record.payload_store.is_empty(), "payloads never persist");

        let history = db.get_execution_history(10).unwrap();
        assert!(history.iter().any(|s| s.dry_run));

        assert!(db.get_execution_record("nope").is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn legacy_schema_migrates_on_open() {
        let path = temp_db_path("legacy");
        {
            // Pre-migration schema: no steps_json / dry_run columns.
            let conn = Connection::open(&path).unwrap();
            conn.execute(
                "CREATE TABLE execution_history (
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
            )
            .unwrap();
            conn.execute(
                "INSERT INTO execution_history (id, goal, status, created_at_ms, duration_ms, step_count, has_error, final_answer)
                 VALUES ('legacy_1', 'old goal', 'completed', 1700000000000, 10, 0, 0, 'old answer');",
                [],
            )
            .unwrap();
        }

        let db = Database::new(&path).unwrap();
        let history = db.get_execution_history(10).unwrap();
        assert_eq!(history.len(), 1);
        assert!(!history[0].dry_run, "migrated rows default dry_run=false");

        let record = db
            .get_execution_record("legacy_1")
            .expect("legacy row must reconstruct");
        assert!(record.steps.is_empty(), "no steps_json in legacy rows");
        assert_eq!(record.final_answer.as_deref(), Some("old answer"));

        // Saving into the migrated schema works.
        db.save_execution(&sample_summary(false), None, None).unwrap();
        assert!(db.get_execution_record("exec_roundtrip").is_some());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn conversation_crud_and_messages_round_trip() {
        let db = Database::open_in_memory().unwrap();
        let conv = db.create_conversation("conv_1", "Morning check-in", 1000).unwrap();
        assert_eq!(conv.title, "Morning check-in");
        assert!(!conv.pinned);
        assert!(!conv.archived);

        db.upsert_conversation_message(&ConversationMessageRecord {
            id: "msg_1".to_string(),
            conversation_id: "conv_1".to_string(),
            role: "user".to_string(),
            content: "Hello Dex".to_string(),
            timestamp_ms: 1001,
            execution_id: None,
            status: None,
            steps_json: None,
        })
        .unwrap();

        db.rename_conversation("conv_1", "Updated title", 1005).unwrap();
        db.set_conversation_pinned("conv_1", true).unwrap();

        let listed = db.list_conversations(false).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].title, "Updated title");
        assert!(listed[0].pinned);
        assert_eq!(listed[0].message_count, 1);

        let loaded = db.get_conversation("conv_1").unwrap().unwrap();
        assert_eq!(loaded.messages.len(), 1);
        assert_eq!(loaded.messages[0].content, "Hello Dex");

        db.set_conversation_archived("conv_1", true).unwrap();
        assert!(db.list_conversations(false).unwrap().is_empty());
        assert_eq!(db.list_conversations(true).unwrap().len(), 1);

        db.set_conversation_archived("conv_1", false).unwrap();
        assert_eq!(db.list_conversations(false).unwrap().len(), 1);

        db.delete_conversation("conv_1").unwrap();
        assert!(db.get_conversation("conv_1").unwrap().is_none());
    }
}