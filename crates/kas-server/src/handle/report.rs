//! Project feed and report listing UI commands.

use super::{Handler, capped_limit, failure};
use crate::mapping;
use kas_protocol::{ApiError, CommandOutput, FeedEntryId, Outcome, ProjectId, TaskId};

/// Default page size for [`kas_protocol::Command::ListFeed`] and [`kas_protocol::Command::ListReports`].
const DEFAULT_LIST_LIMIT: u32 = 50;

impl Handler {
    pub(super) async fn list_feed(
        &self,
        project: ProjectId,
        before: Option<FeedEntryId>,
        limit: Option<u32>,
    ) -> Outcome {
        let before = match parse_opt(before.as_ref(), mapping::parse_feed_entry_id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let capped = capped_limit(limit.unwrap_or(DEFAULT_LIST_LIMIT));
        self.with_project_id(project, |id| async move {
            match self.reports.list_feed(id, before, capped).await {
                Ok(entries) => Outcome::Success {
                    output: CommandOutput::Feed {
                        entries: entries.iter().map(mapping::feed_entry).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_reports(
        &self,
        project: ProjectId,
        task: Option<TaskId>,
        limit: Option<u32>,
    ) -> Outcome {
        let task = match parse_opt(task.as_ref(), mapping::parse_task_id) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        let capped = capped_limit(limit.unwrap_or(DEFAULT_LIST_LIMIT));
        self.with_project_id(project, |id| async move {
            match self.reports.list_reports(id, task, capped).await {
                Ok(reports) => Outcome::Success {
                    output: CommandOutput::Reports {
                        reports: reports.iter().map(mapping::report).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}

fn parse_opt<I, D>(
    id: Option<&I>,
    parse: impl FnOnce(&I) -> Result<D, ApiError>,
) -> Result<Option<D>, ApiError> {
    id.map(parse).transpose()
}
