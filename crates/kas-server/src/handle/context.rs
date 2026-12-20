//! Task context UI command.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{CommandOutput, Outcome, ProjectId, TaskId};

impl Handler {
    pub(super) async fn get_task_context(
        &self,
        project_id: ProjectId,
        task_id: TaskId,
        live: bool,
    ) -> Outcome {
        self.with_project_id(project_id, move |project| async move {
            self.with_task(task_id, move |task| async move {
                let scope = ProjectScope::Project(project);
                if live {
                    return match self.context.build(scope, task, None).await {
                        Ok(pack) => task_context(Some(mapping::live_view(&pack))),
                        Err(err) => failure(err),
                    };
                }
                match self.context.at_start(scope, task).await {
                    Ok(snapshot) => task_context(snapshot.as_ref().map(mapping::snapshot_view)),
                    Err(err) => failure(err),
                }
            })
            .await
        })
        .await
    }
}

fn task_context(context: Option<kas_protocol::TaskContextView>) -> Outcome {
    Outcome::Success {
        output: CommandOutput::TaskContext { context },
    }
}
