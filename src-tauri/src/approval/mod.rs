//! Unified Approval Service (Voice, On-Screen, Telegram) & Local Action Log.
//!
//! - One authoritative service for all three channels; first valid answer wins.
//! - One-time `request_id` (UUID) bound to exact action + target; consumed once.
//! - Voice approval is permitted ONLY for `ApprovalRisk::Low`. Delete, send,
//!   pay, install, shell, and credential actions require On-Screen or Telegram.
//! - Timeout or missing reply always fails closed (`approved = false`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tokio::sync::oneshot;

use crate::privacy::SecretRedactor;
use crate::voice::wakeword::WakeWordEngine;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalChannel {
    OnScreen,
    Telegram,
    Voice,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRisk {
    Low,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub request_id: String,
    pub execution_id: String,
    pub step_id: String,
    pub tool_name: String,
    pub target: String,
    pub action_summary: String,
    pub risk: ApprovalRisk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalDecision {
    pub request_id: String,
    pub approved: bool,
    pub channel: ApprovalChannel,
}

struct PendingEntry {
    request: ApprovalRequest,
    tx: oneshot::Sender<ApprovalDecision>,
}

struct ApprovalState {
    pending: HashMap<String, PendingEntry>,
    order: VecDeque<String>,
}

pub struct ApprovalService {
    state: Mutex<ApprovalState>,
}

static APPROVAL_SERVICE: OnceLock<ApprovalService> = OnceLock::new();

impl ApprovalService {
    pub fn shared() -> &'static Self {
        APPROVAL_SERVICE.get_or_init(Self::new_isolated)
    }

    pub fn new_isolated() -> Self {
        Self {
            state: Mutex::new(ApprovalState {
                pending: HashMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    /// Classify whether an action can be voice-approved (`Low`) or requires
    /// On-Screen / Telegram confirmation (`High`).
    pub fn classify_risk(tool_name: &str, args: &Value) -> ApprovalRisk {
        let t = tool_name.to_lowercase();
        let args_lower = args.to_string().to_lowercase();

        if matches!(
            t.as_str(),
            "execute_terminal"
                | "terminal_session_create"
                | "terminal_session_send"
                | "execute_skill"
                | "self_engineer_skill"
                | "coding_agent"
                | "mcp_call"
        ) {
            return ApprovalRisk::High;
        }

        for kw in [
            "delete",
            "remove",
            "unlink",
            "rmdir",
            "format",
            "send",
            "email",
            "message",
            "pay",
            "purchase",
            "checkout",
            "install",
            "uninstall",
            "password",
            "token",
            "secret",
            "credential",
            "api_key",
            ".ssh",
            ".env",
        ] {
            if t.contains(kw) || args_lower.contains(kw) {
                return ApprovalRisk::High;
            }
        }

        ApprovalRisk::Low
    }

    /// Extract a human-readable exact target from tool arguments.
    pub fn describe_target(tool_name: &str, args: &Value) -> String {
        for key in [
            "path",
            "url",
            "app_name",
            "command",
            "server_name",
            "skill_id",
            "title",
            "target_app",
            "prompt",
        ] {
            if let Some(v) = args.get(key).and_then(|x| x.as_str()) {
                return crate::utils::truncate_str(v, 160).to_string();
            }
        }
        format!("{tool_name}({})", crate::utils::truncate_str(&args.to_string(), 120))
    }

    /// Register a one-time approval request and return a receiver for the first valid answer.
    pub fn register(&self, req: ApprovalRequest) -> oneshot::Receiver<ApprovalDecision> {
        let (tx, rx) = oneshot::channel();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = req.request_id.clone();
        guard.order.retain(|x| x != &id);
        guard.order.push_back(id.clone());
        guard.pending.insert(id, PendingEntry { request: req, tx });
        rx
    }

    /// List currently pending approval requests in FIFO order (for UI / diagnostics).
    pub fn list_pending(&self) -> Vec<ApprovalRequest> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .order
            .iter()
            .filter_map(|id| guard.pending.get(id).map(|e| e.request.clone()))
            .collect()
    }

    /// Resolve a pending one-time request. First valid answer wins; unknown or
    /// already-consumed IDs are rejected; `Voice` is refused for `High` risk.
    pub fn resolve(
        &self,
        request_id: &str,
        channel: ApprovalChannel,
        approved: bool,
    ) -> Result<ApprovalDecision, String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = guard.pending.get(request_id) else {
            return Err(format!(
                "Approval request '{request_id}' not found or already resolved"
            ));
        };

        if channel == ApprovalChannel::Voice && entry.request.risk == ApprovalRisk::High {
            return Err(format!(
                "Voice approval refused for high-risk action '{}' on '{}'. Approve on-screen or via Telegram.",
                entry.request.tool_name, entry.request.target
            ));
        }

        guard.order.retain(|x| x != request_id);
        let entry = guard.pending.remove(request_id).expect("checked above");
        let decision = ApprovalDecision {
            request_id: request_id.to_string(),
            approved,
            channel,
        };
        let _ = entry.tx.send(decision.clone());
        record_action_log(&format!(
            "APPROVAL {:?} ({:?}): tool={} target={} approved={}",
            channel,
            entry.request.risk,
            entry.request.tool_name,
            entry.request.target,
            approved
        ));
        Ok(decision)
    }

    /// Attempt to resolve the oldest pending request deterministically (FIFO)
    /// using a spoken transcript via `WakeWordEngine::parse_voice_approval`.
    pub fn resolve_voice_transcript(&self, transcript: &str) -> Result<Option<ApprovalDecision>, String> {
        let Some(approved) = WakeWordEngine::parse_voice_approval(transcript) else {
            return Ok(None);
        };
        let target_id = {
            let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.order.iter().find(|id| guard.pending.contains_key(*id)).cloned()
        };
        let Some(req_id) = target_id else {
            return Ok(None);
        };
        self.resolve(&req_id, ApprovalChannel::Voice, approved).map(Some)
    }
}

pub fn action_log_path() -> PathBuf {
    dirs::data_dir()
        .map(|p| p.join("Dex").join("logs").join("actions.log"))
        .unwrap_or_else(|| PathBuf::from("actions.log"))
}

/// Append a timestamped, secret-redacted entry to Dex's readable local action log.
pub fn record_action_log(entry: &str) {
    let path = action_log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ts = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let safe = SecretRedactor::redact(entry);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{ts}] {safe}");
    }
}

pub fn read_action_log(limit: usize) -> Vec<String> {
    let path = action_log_path();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let start = lines.len().saturating_sub(limit.max(1));
    lines[start..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn high_risk_refuses_voice_and_first_answer_wins_on_one_time_id() {
        let svc = ApprovalService::new_isolated();
        assert_eq!(
            ApprovalService::classify_risk("execute_terminal", &json!({ "command": "del x" })),
            ApprovalRisk::High
        );
        assert_eq!(
            ApprovalService::classify_risk("write_file", &json!({ "path": "notes.txt" })),
            ApprovalRisk::Low
        );

        let req_high = ApprovalRequest {
            request_id: "req-high-1".to_string(),
            execution_id: "exec-1".to_string(),
            step_id: "step-1".to_string(),
            tool_name: "execute_terminal".to_string(),
            target: "del C:\\tmp\\a.txt".to_string(),
            action_summary: "Run shell command".to_string(),
            risk: ApprovalRisk::High,
        };
        let mut rx_high = svc.register(req_high);

        // Voice approval MUST be refused on high-risk actions
        assert!(svc.resolve_voice_transcript("yes approve").is_err());
        assert!(rx_high.try_recv().is_err());

        // On-screen approval succeeds once and consumes the one-time ID
        let dec = svc.resolve("req-high-1", ApprovalChannel::OnScreen, true).unwrap();
        assert!(dec.approved);
        assert!(rx_high.try_recv().is_ok());

        // Second attempt with the same ID (even from Telegram) must fail
        assert!(svc.resolve("req-high-1", ApprovalChannel::Telegram, false).is_err());
    }

    #[test]
    fn low_risk_accepts_voice_approval() {
        let svc = ApprovalService::new_isolated();
        let req_low = ApprovalRequest {
            request_id: "req-low-1".to_string(),
            execution_id: "exec-2".to_string(),
            step_id: "step-2".to_string(),
            tool_name: "launch_app".to_string(),
            target: "Notepad".to_string(),
            action_summary: "Open Notepad".to_string(),
            risk: ApprovalRisk::Low,
        };
        let _rx = svc.register(req_low);
        let res = svc.resolve_voice_transcript("yes go ahead").unwrap().unwrap();
        assert!(res.approved);
        assert_eq!(res.channel, ApprovalChannel::Voice);
    }

    #[test]
    fn fifo_voice_order_and_timeout_means_no() {
        let svc = ApprovalService::new_isolated();
        let make = |id: &str, tool: &str| ApprovalRequest {
            request_id: id.to_string(),
            execution_id: "exec-fifo".to_string(),
            step_id: id.to_string(),
            tool_name: tool.to_string(),
            target: id.to_string(),
            action_summary: tool.to_string(),
            risk: ApprovalRisk::Low,
        };
        let mut rx1 = svc.register(make("first", "launch_app"));
        let mut rx2 = svc.register(make("second", "launch_app"));

        // First voice reply resolves "first" (oldest), not arbitrary HashMap order.
        let d1 = svc.resolve_voice_transcript("yes").unwrap().unwrap();
        assert_eq!(d1.request_id, "first");
        assert!(d1.approved);
        assert!(rx1.try_recv().unwrap().approved);

        // Timeout channel always resolves to approved = false.
        let d2 = svc.resolve("second", ApprovalChannel::Timeout, false).unwrap();
        assert!(!d2.approved);
        assert_eq!(d2.channel, ApprovalChannel::Timeout);
        assert!(!rx2.try_recv().unwrap().approved);
        assert!(svc.list_pending().is_empty());
    }
}
