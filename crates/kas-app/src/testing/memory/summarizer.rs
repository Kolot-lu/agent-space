//! Echo [`Summarizer`](crate::ports::Summarizer) for tests.

use crate::AppResult;
use crate::ports::{Summarizer, SummaryRequest};

/// Returns `"summary of <path>: <first 80 chars of input>"`.
#[derive(Default)]
pub struct FakeSummarizer;

impl FakeSummarizer {
    /// Echo summarizer.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Summarizer for FakeSummarizer {
    async fn summarize(&self, request: SummaryRequest) -> AppResult<String> {
        let preview: String = request.input.chars().take(80).collect();
        Ok(format!("summary of {}: {preview}", request.path))
    }
}
