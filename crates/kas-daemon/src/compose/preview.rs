//! Preview: server detection over the real socket and process adapters.

use kas_app::{AgentRootsFromAgents, AgentService, Deps, Exclusions, PreviewPorts, PreviewService};
use kas_runtime::{OsListeningPorts, SysinfoProcessInfo};
use kas_server::ShutdownHandle;
use std::sync::Arc;

/// Builds the service. Every socket of this process (UI, MCP, iroh) is excluded by pid.
pub(super) fn build(deps: &Deps, agents: &Arc<AgentService>) -> Arc<PreviewService> {
    PreviewService::new(
        deps.clone(),
        PreviewPorts {
            listening: Arc::new(OsListeningPorts::new()),
            procs: Arc::new(SysinfoProcessInfo::new()),
            roots: Arc::new(AgentRootsFromAgents::new(deps.clone(), Arc::clone(agents))),
        },
        Exclusions::new(Some(std::process::id()), []),
    )
}

/// Starts the scan loop; it ends when shutdown is requested.
pub(super) fn start(preview: &Arc<PreviewService>, shutdown: &ShutdownHandle) {
    let preview = Arc::clone(preview);
    let shutdown = shutdown.clone();
    tokio::spawn(async move {
        preview.run(async move { shutdown.wait().await }).await;
    });
}
