//! Task timeline UI command.

use super::Handler;
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_task_timeline(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            super::mapped(
                self.timeline.task_timeline(ProjectScope::Owner, id).await,
                |timeline| CommandOutput::TaskTimeline {
                    timeline: mapping::task_timeline(&timeline),
                },
            )
        })
        .await
    }
}
