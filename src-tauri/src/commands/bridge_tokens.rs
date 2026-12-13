//! Tauri IPC Command Handlers for scoped local-bridge tokens.
//!
//! The full-access bridge token (bridge.token) is created at startup and
//! never leaves the machine through IPC. These commands only manage the
//! optional least-privilege scoped tokens (goal / read): status reports
//! presence booleans, generation returns the new value exactly once, and
//! revocation deletes it everywhere.

use crate::native::local_bridge::{
    generate_scoped_bridge_token, revoke_scoped_bridge_token, scoped_bridge_token_status,
    BridgeScope,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BridgeTokenStatus {
    pub has_goal_token: bool,
    pub has_read_token: bool,
}

#[tauri::command]
pub async fn get_bridge_token_status() -> Result<BridgeTokenStatus, String> {
    let (has_goal_token, has_read_token) = scoped_bridge_token_status();
    Ok(BridgeTokenStatus {
        has_goal_token,
        has_read_token,
    })
}

/// Mint or rotate a scoped token. Returns the token value once — the UI
/// must show it immediately; only its presence is queryable afterwards.
#[tauri::command]
pub async fn generate_bridge_token(scope: String) -> Result<String, String> {
    generate_scoped_bridge_token(BridgeScope::parse_scoped(&scope)?)
}

#[tauri::command]
pub async fn revoke_bridge_token(scope: String) -> Result<(), String> {
    revoke_scoped_bridge_token(BridgeScope::parse_scoped(&scope)?)
}
