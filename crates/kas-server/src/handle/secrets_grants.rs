//! One-shot secret grants and denials from the permission request.

use super::Handler;
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, ProjectId, SecretId};

impl Handler {
    pub(super) async fn allow_secret_once(
        &self,
        project: ProjectId,
        agent: kas_protocol::AgentId,
        secret: SecretId,
    ) -> Outcome {
        let agent = match mapping::parse_agent_id(&agent) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_secret(project, secret, |project_id, secret_id| async move {
            super::mapped(
                self.secrets.allow_once(project_id, agent, secret_id).await,
                |()| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn deny_secret_grant(
        &self,
        project: ProjectId,
        secret: SecretId,
        agent: Option<kas_protocol::AgentId>,
    ) -> Outcome {
        let agent = match agent.as_ref().map(mapping::parse_agent_id).transpose() {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_secret(project, secret, |project_id, secret_id| async move {
            super::mapped(
                self.secrets
                    .record_denied(project_id, secret_id, agent)
                    .await,
                |()| CommandOutput::Done,
            )
        })
        .await
    }
}
