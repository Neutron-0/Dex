//! Cooperative cancellation for in-flight dispatch.
//!
//! `ExecutionRuntime::cancel_execution` has always flipped the execution to
//! `Cancelled`, but the run loop only observed that *between* steps: a
//! long `type_text` (10k chars ≈ 80 s of synthetic keystrokes) or a polling
//! wait kept actuating after the user hit Stop/Esc. This module carries a
//! per-execution token through the task that runs the execution, so nested
//! tool code can observe cancellation without changing `Tool::execute`'s
//! signature.
//!
//! Outside a scoped task (e.g. the local bridge, background voice skill),
//! `check()` is a no-op by design.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err(CANCELLED_MESSAGE.to_string())
        } else {
            Ok(())
        }
    }
}

/// User-facing reason attached to every cooperative abort.
pub const CANCELLED_MESSAGE: &str = "Cancelled by user before completion";

tokio::task_local! {
    static CURRENT: CancellationToken;
}

/// Run `future` with `token` visible to every nested await on this task.
pub async fn scope<F>(token: CancellationToken, future: F) -> F::Output
where
    F: std::future::Future,
{
    CURRENT.scope(token, future).await
}

/// Token bound to the current task, if the task is a cancelled-able execution.
pub fn current() -> Option<CancellationToken> {
    CURRENT.try_with(|token| token.clone()).ok()
}

/// True when the current task's execution has been cancelled.
pub fn cancelled() -> bool {
    current().is_some_and(|token| token.is_cancelled())
}

/// Fail-fast helper for long loops: `?` in any tool path aborts the step.
pub fn check() -> Result<(), String> {
    match current() {
        Some(token) => token.check(),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_flips_once_and_stays_cancelled() {
        let token = CancellationToken::new();
        assert!(!token.is_cancelled());
        assert!(token.check().is_ok());
        token.cancel();
        assert!(token.is_cancelled());
        assert!(token.check().is_err());
        // Idempotent: repeated cancels must not panic or reset.
        token.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn check_without_scope_is_a_no_op() {
        assert!(!cancelled());
        assert!(check().is_ok());
    }

    #[tokio::test]
    async fn scope_propagates_into_nested_awaits_only() {
        let token = CancellationToken::new();
        let observer = token.clone();
        scope(token.clone(), async move {
            assert!(check().is_ok());
            observer.cancel();
            // Cancellation is visible through free functions and the token.
            assert!(cancelled());
            assert!(check().is_err());
        })
        .await;
        // Task-local scope ended: no leakage to the caller context.
        assert!(!cancelled());
        assert!(check().is_ok());
    }
}
