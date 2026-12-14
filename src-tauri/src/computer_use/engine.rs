//! Closed-Loop Computer-Use Execution Engine
//!
//! Implements the `OBSERVE -> PLAN -> ACT -> VERIFY -> RECOVER` loop with:
//! - Grounded target resolution bound to fresh `DesktopObservation` IDs
//! - Automatic staleness detection & re-observation
//! - Post-action verification (`VerificationSpec`)
//! - Bounded recovery (`max_retries`) without infinite loops
//! - Secret-redacted `ExecutionTraceEntry` observability

use super::perception::{
    DesktopObservation, GroundedTarget, PerceptionBackend, UnifiedPerceptionEngine,
};
use crate::native::{browser_bridge::{BrowserAction, BrowserBridge}, screen_capture, win32};
use crate::privacy::{ContextRequest, PrivacyGate, PurposeTag, SignalType};
use crate::tools::computer::ComputerTool;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "primitive", rename_all = "snake_case")]
pub enum ActionPrimitive {
    ReadUiState,
    CaptureScreenshot,
    InspectBrowser { query: Option<String> },
    FocusWindow { title: String },
    SwitchWindow { title: String },
    OpenApp { app_name: String },
    CloseApp { title: String },
    ResizeMoveWindow { title: String, x: i32, y: i32, width: i32, height: i32 },
    ClickElement { target: String, button: Option<String> },
    DoubleClick { target: String },
    RightClick { target: String },
    TypeText { text: String, target: Option<String> },
    SendHotkey { combination: String },
    KeyPressRelease { key: String },
    Scroll { delta_lines: i32 },
    DragDrop { from_x: i32, from_y: i32, to_x: i32, to_y: i32 },
    SelectText,
    CopySelection,
    PasteText,
    WaitForState { target_or_title: String, timeout_ms: u64 },
    DetectDialogOrError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VerificationSpec {
    None,
    WindowFocused { title_contains: String },
    WindowAppeared { title_contains: String },
    WindowClosed { title_contains: String },
    ElementPresent { target_contains: String },
    FileExists { path: String, expected_substring: Option<String> },
    ScreenChanged,
    BrowserTitleOrUrlChanged { previous_title: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRequest {
    pub task_id: String,
    pub step_id: String,
    pub primitive: ActionPrimitive,
    pub verify: VerificationSpec,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default = "default_observation_ttl_ms")]
    pub observation_ttl_ms: u64,
}

fn default_max_retries() -> u32 {
    2
}

fn default_observation_ttl_ms() -> u64 {
    5000
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionTraceEntry {
    pub task_id: String,
    pub step_id: String,
    pub active_app: String,
    pub selected_backend: PerceptionBackend,
    pub observation_id: String,
    pub observation_timestamp_ms: u64,
    pub action_status: String,
    pub verification_passed: bool,
    pub verification_detail: String,
    pub recovery_attempts: u32,
    pub failure_reason: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub success: bool,
    pub verified: bool,
    pub summary: String,
    pub observation_id: String,
    pub recovery_attempts: u32,
    pub trace: ExecutionTraceEntry,
}

pub struct ComputerUseEngine {
    perception: Arc<UnifiedPerceptionEngine>,
    /// Window the engine last focused/switched to. Keyboard primitives are
    /// refused when the foreground window no longer matches it, so stolen
    /// focus cannot silently redirect typed text or hotkeys.
    focus_binding: std::sync::Mutex<Option<win32::ForegroundBinding>>,
}

impl Default for ComputerUseEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputerUseEngine {
    pub fn new() -> Self {
        Self {
            perception: Arc::new(UnifiedPerceptionEngine::new()),
            focus_binding: std::sync::Mutex::new(None),
        }
    }

    pub fn perception(&self) -> &UnifiedPerceptionEngine {
        &self.perception
    }

    /// Bind keyboard input to the window that is foreground *now*.
    fn remember_focus(&self) {
        let snapshot = win32::foreground_window();
        let mut guard = self
            .focus_binding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = snapshot;
    }

    fn clear_focus_binding(&self) {
        let mut guard = self
            .focus_binding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }

    /// Fail closed when keyboard input would land somewhere other than the
    /// window this engine focused. No binding means "no declared target", in
    /// which case behavior is unchanged (best-effort foreground typing).
    fn assert_focus_held(&self) -> Result<(), String> {
        let guard = self
            .focus_binding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match guard.as_ref() {
            Some(expected) => win32::verify_foreground(expected),
            None => Ok(()),
        }
    }

    /// Execute a single closed-loop `OBSERVE -> ACT -> VERIFY -> RECOVER` cycle.
    pub async fn execute_action(
        &self,
        req: ActionRequest,
        prior_obs: Option<&DesktopObservation>,
    ) -> ActionOutcome {
        let started = Instant::now();
        let need_hash = matches!(req.verify, VerificationSpec::ScreenChanged);

        // 1. OBSERVE (and check staleness if prior observation was supplied)
        let mut obs = self.perception.observe(need_hash).await;
        if let Some(prev) = prior_obs {
            if prev.is_stale_compared_to(&obs, req.observation_ttl_ms) {
                obs = self.perception.observe(need_hash).await;
            }
        }

        let mut recovery_attempts = 0u32;
        let mut last_error: Option<String> = None;

        for attempt in 0..=req.max_retries {
            // Stop/Esc trips the execution's token; abort before re-actuating.
            if crate::cancel::cancelled() {
                last_error = Some(crate::cancel::CANCELLED_MESSAGE.to_string());
                break;
            }
            if attempt > 0 {
                recovery_attempts += 1;
                // RECOVER: collect fresh observation before retrying
                obs = self.perception.observe(need_hash).await;
                tokio::time::sleep(Duration::from_millis(120)).await;
            }

            // 2. ACT using the best backend for the requested primitive
            let act_res = self.dispatch_primitive(&req.primitive, &obs).await;
            if let Err(err) = act_res {
                // A dispatch error can mean "partially landed" (first click
                // of a double-click, half-typed text, drag started). Blindly
                // retrying duplicates input. Input-emitting primitives fail
                // closed here; grounding/lookup failures for click-family
                // targets still get fresh-observation retries.
                if matches!(
                    req.primitive,
                    ActionPrimitive::TypeText { .. }
                        | ActionPrimitive::PasteText
                        | ActionPrimitive::SelectText
                        | ActionPrimitive::CopySelection
                        | ActionPrimitive::SendHotkey { .. }
                        | ActionPrimitive::KeyPressRelease { .. }
                        | ActionPrimitive::DragDrop { .. }
                ) {
                    last_error = Some(format!(
                        "Dispatch failed for non-idempotent input primitive (not retried to avoid duplicate input): {err}"
                    ));
                    break;
                }
                last_error = Some(err);
                continue;
            }

            // 3. VERIFY postcondition, polling briefly: cold Electron/browser
            // UIs need 300ms-3s to settle; the old single 80ms sample turned
            // successful actions into false "unverified" failures.
            let verify_deadline_polls: &[u64] = if matches!(req.verify, VerificationSpec::None) {
                &[80]
            } else {
                &[80, 200, 400, 800, 1200]
            };
            let (mut verified, mut detail) = (false, String::new());
            for settle_ms in verify_deadline_polls.iter() {
                if crate::cancel::cancelled() {
                    detail = crate::cancel::CANCELLED_MESSAGE.to_string();
                    break;
                }
                tokio::time::sleep(Duration::from_millis(*settle_ms)).await;
                let (v, d) = self.verify_postcondition(&req.verify, &obs).await;
                verified = v;
                detail = d;
                if verified {
                    break;
                }
            }
            if verified {
                let dur = started.elapsed().as_millis() as u64;
                let safe_detail = PrivacyGate::shared().sanitize_text(&detail);
                let trace = ExecutionTraceEntry {
                    task_id: req.task_id,
                    step_id: req.step_id,
                    active_app: obs.active_process.clone(),
                    selected_backend: obs.selected_backend,
                    observation_id: obs.observation_id.clone(),
                    observation_timestamp_ms: obs.timestamp_ms,
                    action_status: "verified".to_string(),
                    verification_passed: true,
                    verification_detail: safe_detail.clone(),
                    recovery_attempts,
                    failure_reason: None,
                    duration_ms: dur,
                };
                return ActionOutcome {
                    success: true,
                    verified: true,
                    summary: safe_detail,
                    observation_id: obs.observation_id,
                    recovery_attempts,
                    trace,
                };
            }

            last_error = Some(format!("Verification failed: {detail}"));

            // The primitive WAS dispatched successfully; only verification
            // failed (often just UI lag). Re-dispatching typing/paste/hotkey/
            // click primitives would duplicate input — type the text twice,
            // submit the message twice, double-click. Surface unverified
            // instead of retrying non-idempotent actions.
            if matches!(
                req.primitive,
                ActionPrimitive::TypeText { .. }
                    | ActionPrimitive::PasteText
                    | ActionPrimitive::SelectText
                    | ActionPrimitive::SendHotkey { .. }
                    | ActionPrimitive::KeyPressRelease { .. }
                    | ActionPrimitive::ClickElement { .. }
                    | ActionPrimitive::DoubleClick { .. }
                    | ActionPrimitive::RightClick { .. }
                    | ActionPrimitive::DragDrop { .. }
                    | ActionPrimitive::OpenApp { .. }
                    | ActionPrimitive::Scroll { .. }
            ) {
                last_error = Some(format!(
                    "Dispatched but verification failed (not retried to avoid duplicate input): {detail}"
                ));
                break;
            }
        }

        let dur = started.elapsed().as_millis() as u64;
        let reason = PrivacyGate::shared()
            .sanitize_text(&last_error.unwrap_or_else(|| "Action failed".to_string()));
        let trace = ExecutionTraceEntry {
            task_id: req.task_id,
            step_id: req.step_id,
            active_app: obs.active_process.clone(),
            selected_backend: obs.selected_backend,
            observation_id: obs.observation_id.clone(),
            observation_timestamp_ms: obs.timestamp_ms,
            action_status: "failed".to_string(),
            verification_passed: false,
            verification_detail: reason.clone(),
            recovery_attempts,
            failure_reason: Some(reason.clone()),
            duration_ms: dur,
        };

        ActionOutcome {
            success: false,
            verified: false,
            summary: reason,
            observation_id: obs.observation_id,
            recovery_attempts,
            trace,
        }
    }

    async fn dispatch_primitive(
        &self,
        primitive: &ActionPrimitive,
        obs: &DesktopObservation,
    ) -> Result<(), String> {
        let gate = PrivacyGate::shared();

        match primitive {
            ActionPrimitive::ReadUiState => Ok(()),

            ActionPrimitive::CaptureScreenshot => {
                gate.check_access(
                    &ContextRequest::new(SignalType::ScreenCapture, PurposeTag::DirectTool)
                        .with_metadata("target_app", obs.active_process.clone()),
                )
                .map_err(|e| e.to_string())?;
                screen_capture::capture_active_window_jpeg_base64().map(|_| ())
            }

            ActionPrimitive::InspectBrowser { query } => {
                let bridge = BrowserBridge::new();
                let nodes = bridge.get_active_dom_tree(query.as_deref());
                if nodes.is_empty() && obs.is_browser {
                    return Err("No DOM nodes returned from active browser".to_string());
                }
                Ok(())
            }

            ActionPrimitive::FocusWindow { title } | ActionPrimitive::SwitchWindow { title } => {
                win32::focus_window(title)?;
                // Bind keyboard input to what we just focused; if focus later
                // drifts, typing/hotkeys fail instead of hitting another app.
                self.remember_focus();
                Ok(())
            }

            ActionPrimitive::OpenApp { app_name } => {
                win32::launch_app(app_name)?;
                // A launch changes foreground ownership in ways we cannot
                // observe reliably (startup delay, UAC, single-instance
                // activation). Dropping the old binding avoids typing into a
                // stale target; a subsequent FocusWindow re-establishes one.
                self.clear_focus_binding();
                Ok(())
            }

            ActionPrimitive::CloseApp { title } => win32::close_window(title),

            ActionPrimitive::ResizeMoveWindow {
                title,
                x,
                y,
                width,
                height,
            } => {
                // Offscreen/huge geometry can lose a window entirely.
                if *width <= 0 || *height <= 0 || *width > 16_384 || *height > 16_384 {
                    return Err(format!(
                        "ResizeMoveWindow size {width}x{height} out of bounds (must be 1..=16384)"
                    ));
                }
                let hwnd = win32::find_window_by_query(title)
                    .ok_or_else(|| format!("Window '{title}' not found"))?;
                #[cfg(target_os = "windows")]
                unsafe {
                    use windows::Win32::Foundation::HWND;
                    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOZORDER};
                    SetWindowPos(
                        HWND(hwnd as *mut _),
                        None,
                        *x,
                        *y,
                        *width,
                        *height,
                        SWP_NOZORDER,
                    )
                    .map_err(|e| format!("SetWindowPos failed: {e}"))?;
                }
                Ok(())
            }

            ActionPrimitive::ClickElement { target, button } => {
                let grounded: GroundedTarget = self.perception.ground_target(obs, target).await?;
                if grounded.backend == PerceptionBackend::BrowserDom {
                    if let Some(sel) = grounded.selector {
                        let bridge = BrowserBridge::new();
                        if let Ok(res) = bridge.actuate(BrowserAction::Click { selector: sel }) {
                            if res.success {
                                return Ok(());
                            }
                        }
                    }
                }
                if button.as_deref() == Some("right") {
                    // Was: background_click (posts LEFT button messages in
                    // both branches) — right-click actually left-clicked.
                    win32::move_cursor_to(grounded.center_x, grounded.center_y);
                    #[cfg(target_os = "windows")]
                    unsafe {
                        use windows::Win32::UI::Input::KeyboardAndMouse::{
                            mouse_event, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
                        };
                        mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0);
                        mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0);
                    }
                    Ok(())
                } else {
                    ComputerTool::background_click(grounded.center_x, grounded.center_y)
                }
            }

            ActionPrimitive::DoubleClick { target } => {
                let grounded = self.perception.ground_target(obs, target).await?;
                ComputerTool::background_click(grounded.center_x, grounded.center_y)?;
                tokio::time::sleep(Duration::from_millis(40)).await;
                ComputerTool::background_click(grounded.center_x, grounded.center_y)
            }

            ActionPrimitive::RightClick { target } => {
                let grounded = self.perception.ground_target(obs, target).await?;
                win32::move_cursor_to(grounded.center_x, grounded.center_y);
                #[cfg(target_os = "windows")]
                unsafe {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        mouse_event, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
                    };
                    mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0);
                }
                Ok(())
            }

            ActionPrimitive::TypeText { text, target } => {
                if let Some(t) = target {
                    let grounded = self.perception.ground_target(obs, t).await?;
                    if grounded.backend == PerceptionBackend::BrowserDom {
                        if let Some(sel) = grounded.selector {
                            let bridge = BrowserBridge::new();
                            if let Ok(res) = bridge.actuate(BrowserAction::Type {
                                selector: sel,
                                text: text.clone(),
                                clear_first: false,
                            }) {
                                // Only trust the DOM path once the
                                // foreground binding still holds; otherwise
                                // fall through to the grounded physical path.
                                if res.success && self.assert_focus_held().is_ok() {
                                    return Ok(());
                                }
                            }
                        }
                    }
                    ComputerTool::background_click(grounded.center_x, grounded.center_y)?;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                self.assert_focus_held()?;
                win32::type_text(text)
            }

            ActionPrimitive::SendHotkey { combination }
            | ActionPrimitive::KeyPressRelease { key: combination } => {
                self.assert_focus_held()?;
                win32::send_hotkey(combination)
            }

            ActionPrimitive::Scroll { delta_lines } => win32::scroll_mouse(*delta_lines),

            ActionPrimitive::DragDrop {
                from_x,
                from_y,
                to_x,
                to_y,
            } => {
                win32::move_cursor_to(*from_x, *from_y);
                #[cfg(target_os = "windows")]
                unsafe {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                    };
                    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    win32::move_cursor_to(*to_x, *to_y);
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                }
                Ok(())
            }

            ActionPrimitive::SelectText => {
                self.assert_focus_held()?;
                win32::send_hotkey("Ctrl+A")
            }

            ActionPrimitive::CopySelection => {
                gate.check_access(
                    &ContextRequest::new(SignalType::ClipboardRead, PurposeTag::DirectTool)
                        .with_metadata("target_app", obs.active_process.clone()),
                )
                .map_err(|e| e.to_string())?;
                self.assert_focus_held()?;
                win32::send_hotkey("Ctrl+C")
            }

            ActionPrimitive::PasteText => {
                self.assert_focus_held()?;
                win32::send_hotkey("Ctrl+V")
            }

            ActionPrimitive::WaitForState {
                target_or_title,
                timeout_ms,
            } => {
                // Empty needle: `contains("")` is always true, so every wait
                // would vacuously succeed on the first poll.
                if target_or_title.trim().is_empty() {
                    return Err("WaitForState requires a non-empty target_or_title".to_string());
                }
                let capped_ms = (*timeout_ms).min(15_000);
                let deadline = Instant::now() + Duration::from_millis(capped_ms);
                let needle = target_or_title.to_ascii_lowercase();
                while Instant::now() < deadline {
                    crate::cancel::check()?;
                    let current = self.perception.observe(false).await;
                    if current.active_title.to_ascii_lowercase().contains(&needle)
                        || current
                            .elements
                            .iter()
                            .any(|e| e.name.to_ascii_lowercase().contains(&needle))
                    {
                        return Ok(());
                    }
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
                Err(format!(
                    "Timed out waiting for '{target_or_title}' after {capped_ms}ms"
                ))
            }

            ActionPrimitive::DetectDialogOrError => Err(
                "DetectDialogOrError is not implemented: no modal/UAC/error detection available; refusing to report success for an unperformed check"
                    .to_string(),
            ),
        }
    }

    async fn verify_postcondition(
        &self,
        spec: &VerificationSpec,
        pre_obs: &DesktopObservation,
    ) -> (bool, String) {
        // Empty needles make `contains("")` vacuously true — verification
        // would pass against any window/element. Fail closed instead.
        let empty_needle = match spec {
            VerificationSpec::WindowFocused { title_contains }
            | VerificationSpec::WindowAppeared { title_contains }
            | VerificationSpec::WindowClosed { title_contains } => title_contains.trim().is_empty(),
            VerificationSpec::ElementPresent { target_contains } => target_contains.trim().is_empty(),
            _ => false,
        };
        if empty_needle {
            return (false, "Verification failed: empty needle in verification spec".to_string());
        }
        match spec {
            VerificationSpec::None => (true, "Action dispatched (no postcondition required)".to_string()),

            VerificationSpec::WindowFocused { title_contains } => {
                let post = self.perception.observe(false).await;
                let needle = title_contains.to_ascii_lowercase();
                if post.active_title.to_ascii_lowercase().contains(&needle)
                    || post.active_process.to_ascii_lowercase().contains(&needle)
                {
                    (true, format!("Verified foreground window '{}'", post.active_title))
                } else {
                    (
                        false,
                        format!(
                            "Expected foreground window matching '{}', got '{}' ({})",
                            title_contains, post.active_title, post.active_process
                        ),
                    )
                }
            }

            VerificationSpec::WindowAppeared { title_contains } => {
                let found = win32::find_window_by_query(title_contains).is_some();
                if found {
                    (true, format!("Verified window '{}' appeared", title_contains))
                } else {
                    (false, format!("Window matching '{}' not found", title_contains))
                }
            }

            VerificationSpec::WindowClosed { title_contains } => {
                let found = win32::find_window_by_query(title_contains).is_some();
                if !found {
                    (true, format!("Verified window '{}' closed", title_contains))
                } else {
                    (false, format!("Window matching '{}' is still open", title_contains))
                }
            }

            VerificationSpec::ElementPresent { target_contains } => {
                let post = self.perception.observe(false).await;
                let needle = target_contains.to_ascii_lowercase();
                if post
                    .elements
                    .iter()
                    .any(|e| e.name.to_ascii_lowercase().contains(&needle))
                {
                    (true, format!("Verified UI element '{}' present", target_contains))
                } else {
                    (false, format!("UI element '{}' not found in post-action observation", target_contains))
                }
            }

            VerificationSpec::FileExists {
                path,
                expected_substring,
            } => {
                // The verify spec rides along with any primitive (even a
                // Tier0 wait), so it must obey the same policy as read_file:
                // protected paths and anything outside the authorized
                // workspace are refused outright. Otherwise this is a
                // 1-bit-per-call content oracle over arbitrary host files
                // (e.g. probing bridge.token candidates).
                let p = std::path::Path::new(path);
                if crate::native::files::path_is_blocked(p)
                    || !super::AutonomyPolicy::current().path_is_within_workspace(path)
                {
                    (false, "File verification path is not permitted".to_string())
                } else {
                // Bounded verification: stat first; only read (capped at 1 MiB)
                // when a substring check is actually requested. The old
                // read_to_string loaded whole files and false-failed binaries.
                use std::io::Read;
                match std::fs::metadata(path) {
                    Ok(meta) if meta.is_file() => {
                        if let Some(sub) = expected_substring {
                            let mut buf = String::new();
                            match std::fs::File::open(path)
                                .and_then(|f| f.take(1024 * 1024).read_to_string(&mut buf))
                            {
                                Ok(_) if buf.contains(sub.as_str()) => {
                                    (true, format!("Verified file '{}' exists with expected content", path))
                                }
                                Ok(_) => (false, format!("File '{}' exists but missing expected content", path)),
                                Err(e) => (false, format!("File verification read failed for '{}': {e}", path)),
                            }
                        } else {
                            (true, format!("Verified file '{}' exists ({} bytes)", path, meta.len()))
                        }
                    }
                    Ok(_) => (false, format!("Path '{}' exists but is not a file", path)),
                    Err(e) => (false, format!("File verification failed for '{}': {e}", path)),
                }
                }
            }

            VerificationSpec::ScreenChanged => {
                let post = self.perception.observe(true).await;
                if pre_obs.frame_hash.is_some() && post.frame_hash != pre_obs.frame_hash {
                    (true, "Verified screen frame changed after action".to_string())
                } else if post.active_title != pre_obs.active_title {
                    (true, "Verified active window title changed after action".to_string())
                } else {
                    (false, "Screen frame and active window remained unchanged".to_string())
                }
            }

            VerificationSpec::BrowserTitleOrUrlChanged { previous_title } => {
                let post = self.perception.observe(false).await;
                if post.active_title != *previous_title {
                    (true, format!("Verified browser state changed to '{}'", post.active_title))
                } else {
                    (false, "Browser title/state did not change".to_string())
                }
            }
        }
    }
}
