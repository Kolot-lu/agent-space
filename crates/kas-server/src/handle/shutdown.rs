//! UI `Shutdown` command: refuse when agents are busy, otherwise signal graceful stop.

use super::{Handler, done, failure};
use kas_app::AppResult;
use kas_domain::AgentStatus;
use kas_protocol::{ApiError, ErrorCode, Outcome};

impl Handler {
    pub(super) async fn shutdown(&self) -> Outcome {
        match self.any_busy_agent().await {
            Ok(true) => Outcome::Failure {
                error: ApiError {
                    code: ErrorCode::Busy,
                    message: "agents are running; refuse silent shutdown".to_owned(),
                },
            },
            Ok(false) => {
                self.shutdown.request();
                done()
            }
            Err(err) => failure(err),
        }
    }

    async fn any_busy_agent(&self) -> AppResult<bool> {
        let projects = self.projects.list().await?;
        for project in projects {
            let agents = self.agents.list(project.id()).await?;
            if agents.iter().any(|agent| is_busy_status(agent.status())) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn is_busy_status(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Starting
            | AgentStatus::Running
            | AgentStatus::WaitingPermission
            | AgentStatus::WaitingLimit { .. }
            | AgentStatus::Pausing
    )
}
