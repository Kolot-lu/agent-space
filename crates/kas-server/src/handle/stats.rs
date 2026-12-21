//! Model stats UI command.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{CommandOutput, Outcome, ProjectId, StatsWindowDto};

impl Handler {
    pub(super) async fn get_model_stats(
        &self,
        project: Option<ProjectId>,
        window: StatsWindowDto,
    ) -> Outcome {
        let project = match project {
            Some(id) => match mapping::parse_project_id(&id) {
                Ok(id) => Some(id),
                Err(error) => return Outcome::Failure { error },
            },
            None => None,
        };
        match self
            .stats
            .model_stats(
                ProjectScope::Owner,
                project,
                mapping::stats_window_in(window),
            )
            .await
        {
            Ok(stats) => Outcome::Success {
                output: CommandOutput::ModelStats {
                    stats: mapping::model_stats(&stats),
                },
            },
            Err(err) => failure(err),
        }
    }
}
