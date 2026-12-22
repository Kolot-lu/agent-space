//! Preview commands: detected servers per agent.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_protocol::{AgentId, CommandOutput, Outcome};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_CLIENT: AtomicU64 = AtomicU64::new(1);

/// A process-unique id for one UI connection's preview watches.
pub(super) fn next_client_id() -> u64 {
    NEXT_CLIENT.fetch_add(1, Ordering::Relaxed)
}

impl Handler {
    pub(super) async fn list_preview_servers(&self, agent: AgentId) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            match self.preview.list(ProjectScope::Owner, id).await {
                Ok(servers) => Outcome::Success {
                    output: CommandOutput::PreviewServers {
                        servers: servers.iter().map(mapping::preview_server).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn watch_preview(&self, agent: AgentId, on: bool) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            self.preview.watch(self.preview_client, id, on);
            Outcome::Success {
                output: CommandOutput::Done,
            }
        })
        .await
    }
}

impl Drop for Handler {
    fn drop(&mut self) {
        self.preview.drop_client(self.preview_client);
    }
}
