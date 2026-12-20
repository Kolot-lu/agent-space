//! Echo [`Summarizer`](crate::ports::Summarizer) for tests.

use crate::AppError;
use crate::AppResult;
use crate::ports::{Summarizer, SummaryRequest};
use crate::testing::util::lock;
use std::sync::Mutex;

/// Returns `"summary of <path>: <first 80 chars of input>"` and records each call.
#[derive(Default)]
pub struct FakeSummarizer {
    calls: Mutex<Vec<SummaryRequest>>,
    error: Mutex<Option<AppError>>,
}

impl FakeSummarizer {
    /// Echo summarizer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every later [`Summarizer::summarize`] call fail with `error`.
    pub fn fail_with(&self, error: AppError) {
        *lock(&self.error) = Some(error);
    }

    /// Requests passed to [`Summarizer::summarize`], oldest first.
    #[must_use]
    pub fn calls(&self) -> Vec<SummaryRequest> {
        lock(&self.calls).clone()
    }

    /// Paths passed to [`Summarizer::summarize`], oldest first.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        lock(&self.calls)
            .iter()
            .map(|request| request.path.clone())
            .collect()
    }
}

#[async_trait::async_trait]
impl Summarizer for FakeSummarizer {
    async fn summarize(&self, request: SummaryRequest) -> AppResult<String> {
        lock(&self.calls).push(request.clone());
        if let Some(error) = lock(&self.error).clone() {
            return Err(error);
        }
        let preview: String = request.input.chars().take(80).collect();
        Ok(format!("summary of {}: {preview}", request.path))
    }
}
