//! Task timeline UI command.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_task_timeline(&self, task: kas_protocol::TaskId) -> Outcome {
        self.with_task(task, |id| async move {
            match self.timeline.task_timeline(id).await {
                Ok(timeline) => Outcome::Success {
                    output: CommandOutput::TaskTimeline {
                        timeline: mapping::task_timeline(&timeline),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
