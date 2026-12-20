//! Provider limit list / resume-now UI commands.

use super::{Handler, agent_ok, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn list_limits(&self) -> Outcome {
        match self.limits.list().await {
            Ok(states) => {
                let limits = states
                    .iter()
                    .map(|state| {
                        let name = self.limits.provider_name(&state.provider);
                        mapping::limit_state(state, &name)
                    })
                    .collect();
                Outcome::Success {
                    output: CommandOutput::Limits { limits },
                }
            }
            Err(err) => failure(err),
        }
    }

    pub(super) async fn resume_agent_now(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            match self
                .limits
                .resume_now(kas_app::ProjectScope::Owner, id)
                .await
            {
                Ok(agent) => agent_ok(&agent),
                Err(err) => failure(err),
            }
        })
        .await
    }
}
