//! Asking the model for one summary, and what happens to an answer that talks to a person.

use super::build::MAX_CALLS;
use super::refused::RefusedTree;
use super::reply::addresses_a_person;
use super::{MemoryService, Walk};
use crate::ports::SummaryRequest;
use crate::{AppError, AppResult};

/// Folder summaries stay within this many words.
const FOLDER_WORDS: u32 = 120;
/// Project overview summaries stay within this many words.
const OVERVIEW_WORDS: u32 = 200;

impl MemoryService {
    /// The summary of `tree`, asked for a second time when the first answer talks to a person.
    ///
    /// A tree refused twice is not asked for again for some hours.
    pub(super) async fn ask_summary(
        &self,
        walk: &mut Walk,
        tree: RefusedTree,
        depth: u32,
        input: String,
    ) -> AppResult<String> {
        if self.summaries_refused.holds(&tree, self.deps.clock.now()) {
            return Err(refused());
        }
        if walk.calls >= MAX_CALLS {
            return Err(AppError::Provider("summary call cap reached".into()));
        }
        walk.calls = walk.calls.saturating_add(1);
        let max_words = if tree.path.is_empty() {
            OVERVIEW_WORDS
        } else {
            FOLDER_WORDS
        };
        let request = SummaryRequest {
            project: walk.project,
            repo: walk.repo,
            path: tree.path.clone(),
            input,
            max_words,
        };
        let text = self.memory.summarizer.summarize(request.clone()).await?;
        if !addresses_a_person(&text) {
            return Ok(text);
        }
        // The second try must leave a call for each of the `depth` folders open above.
        if walk.calls.saturating_add(depth) < MAX_CALLS {
            walk.calls = walk.calls.saturating_add(1);
            let text = self.memory.summarizer.summarize(request).await?;
            if !addresses_a_person(&text) {
                return Ok(text);
            }
            tracing::warn!(path = %tree.path, "summary refused twice; pausing this tree");
            self.summaries_refused.pause(tree, self.deps.clock.now());
        }
        Err(refused())
    }
}

fn refused() -> AppError {
    AppError::Provider("summary reads like a reply to a person".into())
}
