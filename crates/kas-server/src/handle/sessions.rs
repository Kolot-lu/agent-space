//! Agent session policy, live-session slots, sleep and wake commands.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) fn get_session_policy(&self) -> Outcome {
        self.session_policy_ok(&self.sessions.policy())
    }

    pub(super) async fn set_session_policy(&self, policy: kas_protocol::SessionPolicy) -> Outcome {
        match self
            .sessions
            .set_policy(mapping::session_policy_in(policy))
            .await
        {
            Ok(saved) => self.session_policy_ok(&saved),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn get_session_slots(&self) -> Outcome {
        match self.sessions.slots_view().await {
            Ok(view) => Outcome::Success {
                output: CommandOutput::SessionSlots {
                    slots: mapping::session_slots(&view),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn sleep_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.sleep(ProjectScope::Owner, id))
            .await
    }

    pub(super) async fn wake_agent(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| self.agents.wake(ProjectScope::Owner, id))
            .await
    }

    pub(super) async fn start_queued_now(&self, agent: kas_protocol::AgentId) -> Outcome {
        self.agent_mutation(agent, |id| {
            self.agents.start_queued_now(ProjectScope::Owner, id)
        })
        .await
    }

    fn session_policy_ok(&self, policy: &kas_app::ports::SessionPolicy) -> Outcome {
        Outcome::Success {
            output: CommandOutput::SessionPolicy {
                policy: mapping::session_policy(policy),
                auto_cap: self.sessions.auto_cap(),
            },
        }
    }
}
