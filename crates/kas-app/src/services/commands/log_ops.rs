//! Run-log query helpers for [`super::CommandService`] (keeps `ops.rs` under 300 lines).

use super::CommandService;
use crate::ports::{RunLogLine, RunLogSize, RunLogStore, search_numbered_lines};
use crate::{AppResult, ProjectScope};
use kas_domain::{CommandId, CommandRun};
use std::sync::Arc;

impl CommandService {
    /// Reads numbered lines from the on-disk run log (falls back to the ring buffer).
    ///
    /// UI `GetCommandOutput` keeps using [`Self::output`] (ring buffer). MCP budgeted tools
    /// prefer this path when a [`crate::ports::RunLogStore`] is wired.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is unknown.
    pub fn read_log(
        &self,
        scope: ProjectScope,
        id: CommandId,
        from: u64,
        count: usize,
    ) -> AppResult<Vec<RunLogLine>> {
        if let Some(lines) =
            self.with_store(scope, id, |store, run| store.read(run, from, count))?
        {
            return Ok(lines);
        }
        let state = self.lock_state();
        let lines = state.output_tail(id, usize::MAX);
        let from = from.max(1);
        Ok(lines
            .into_iter()
            .enumerate()
            .filter_map(|(index, text)| {
                let number = index as u64 + 1;
                (number >= from).then_some(RunLogLine { number, text })
            })
            .take(count)
            .collect())
    }

    /// Case-insensitive substring search over the run log.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is unknown.
    pub fn search_log(
        &self,
        scope: ProjectScope,
        id: CommandId,
        query: &str,
        max_hits: usize,
    ) -> AppResult<Vec<RunLogLine>> {
        self.search_log_context(scope, id, query, max_hits, 0)
    }

    /// Search with surrounding context lines (for MCP).
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is unknown.
    pub fn search_log_context(
        &self,
        scope: ProjectScope,
        id: CommandId,
        query: &str,
        max_hits: usize,
        context: usize,
    ) -> AppResult<Vec<RunLogLine>> {
        if let Some(hits) = self.with_store(scope, id, |store, run| {
            store.search(run, query, max_hits, context)
        })? {
            return Ok(hits);
        }
        let state = self.lock_state();
        Ok(search_numbered_lines(
            state.output_tail(id, usize::MAX),
            query,
            max_hits,
        ))
    }

    /// Log size facts for `command_status`.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is unknown.
    pub fn log_size(&self, scope: ProjectScope, id: CommandId) -> AppResult<RunLogSize> {
        if let Some(size) = self.with_store(scope, id, |store, run| store.size(run))? {
            return Ok(size);
        }
        let state = self.lock_state();
        let lines = state.output_tail(id, usize::MAX);
        Ok(RunLogSize {
            lines: lines.len() as u64,
            bytes: lines.iter().map(|l| l.len() as u64 + 1).sum(),
            truncated_middle: false,
            dropped_lines: 0,
        })
    }

    /// Trailing lines remasked with the current project redactor.
    pub async fn remask_lines(
        &self,
        project: kas_domain::ProjectId,
        lines: Vec<String>,
    ) -> Vec<String> {
        let Some(redaction) = self.redaction() else {
            return lines;
        };
        let Ok(redactor) = redaction.ensure(project).await else {
            return lines;
        };
        lines
            .into_iter()
            .map(|line| match redactor.redact(&line) {
                std::borrow::Cow::Borrowed(_) => line,
                std::borrow::Cow::Owned(masked) => masked,
            })
            .collect()
    }

    /// Bound run-log store, when compose wired one.
    #[must_use]
    pub fn run_logs(&self) -> Option<Arc<dyn crate::ports::RunLogStore>> {
        self.deps.run_logs.clone()
    }

    fn with_store<T>(
        &self,
        scope: ProjectScope,
        id: CommandId,
        f: impl FnOnce(&dyn RunLogStore, &CommandRun) -> AppResult<T>,
    ) -> AppResult<Option<T>> {
        let run = {
            let state = self.lock_state();
            let run = state.get_run(id)?;
            scope.check_ref(run)?;
            run.clone()
        };
        match &self.deps.run_logs {
            Some(store) => f(store.as_ref(), &run).map(Some),
            None => Ok(None),
        }
    }
}
