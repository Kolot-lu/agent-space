//! Panic preview and panic UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_panic_preview(&self) -> Outcome {
        match self.panic.preview().await {
            Ok(preview) => Outcome::Success {
                output: CommandOutput::PanicPreview {
                    running_commands: preview.running_commands,
                    queued_commands: preview.queued_commands,
                    agents: preview
                        .agents
                        .iter()
                        .map(|agent| mapping::agent_id_out(agent.id()))
                        .collect(),
                    projects: preview
                        .projects
                        .iter()
                        .map(|id| mapping::project_id_out(*id))
                        .collect(),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn panic_all(&self) -> Outcome {
        let report = self.panic.panic().await;
        Outcome::Success {
            output: CommandOutput::PanicReport {
                killed_commands: report.killed_commands,
                cancelled_commands: report.cancelled_commands,
                paused_agents: report
                    .paused
                    .iter()
                    .map(|agent| mapping::agent_id_out(agent.id()))
                    .collect(),
                projects: report
                    .projects
                    .iter()
                    .map(|id| mapping::project_id_out(*id))
                    .collect(),
                failures: report.failures,
            },
        }
    }
}
