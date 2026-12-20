//! Scripted [`CompletionGate`] for service tests.

use crate::ports::{CompletionGate, GateFailure};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::Task;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Returns a fixed failure list and counts [`CompletionGate::check`] calls.
pub struct FakeCompletionGate {
    failures: Mutex<Vec<GateFailure>>,
    error: Mutex<Option<String>>,
    calls: AtomicUsize,
}

impl FakeCompletionGate {
    /// Gate that always passes.
    #[must_use]
    pub fn pass() -> Self {
        Self {
            failures: Mutex::new(Vec::new()),
            error: Mutex::new(None),
            calls: AtomicUsize::new(0),
        }
    }

    /// Gate that returns `failures` on every check.
    #[must_use]
    pub fn fail(failures: Vec<GateFailure>) -> Self {
        let gate = Self::pass();
        *lock(&gate.failures) = failures;
        gate
    }

    /// Next checks return [`crate::AppError::Runtime`] with `message`.
    pub fn fail_with(&self, message: impl Into<String>) {
        *lock(&self.error) = Some(message.into());
    }

    /// How many times [`CompletionGate::check`] ran.
    #[must_use]
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Default for FakeCompletionGate {
    fn default() -> Self {
        Self::pass()
    }
}

#[async_trait::async_trait]
impl CompletionGate for FakeCompletionGate {
    async fn check(&self, _task: &Task) -> AppResult<Vec<GateFailure>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(message) = lock(&self.error).clone() {
            return Err(AppError::Runtime(message));
        }
        Ok(lock(&self.failures).clone())
    }
}
