//! Echo [`Summarizer`](crate::ports::Summarizer) for tests.

use crate::AppError;
use crate::AppResult;
use crate::ports::{Summarizer, SummaryRequest};
use crate::testing::util::lock;
use std::collections::VecDeque;
use std::sync::Mutex;

/// Returns `"summary of <path>: <first 80 chars of input>"` and records each call.
#[derive(Default)]
pub struct FakeSummarizer {
    calls: Mutex<Vec<SummaryRequest>>,
    error: Mutex<Option<AppError>>,
    replies: Mutex<VecDeque<String>>,
}

impl FakeSummarizer {
    /// Echo summarizer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers the next calls with `replies`, in order, before echoing again.
    pub fn reply_with(&self, replies: &[&str]) {
        lock(&self.replies).extend(replies.iter().map(|reply| (*reply).to_owned()));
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
        if let Some(reply) = lock(&self.replies).pop_front() {
            return Ok(reply);
        }
        let preview: String = request.input.chars().take(80).collect();
        Ok(format!("summary of {}: {preview}", request.path))
    }
}
