//! Preview: server detection over the real socket and process adapters.

use kas_app::{
    AgentRootsFromAgents, AgentService, Deps, Exclusions, PreviewPorts, PreviewRepo,
    PreviewService, ScreenshotPorts,
};
use kas_runtime::{ChromeScreenshotTaker, OsListeningPorts, SysinfoProcessInfo};
use kas_server::ShutdownHandle;
use kas_store::Store;
use std::sync::Arc;

/// Builds the service. Every socket of this process (UI, MCP, iroh) is excluded by pid.
pub(super) fn build(
    deps: &Deps,
    agents: &Arc<AgentService>,
    store: &Store,
    injected: Option<PreviewPorts>,
) -> Arc<PreviewService> {
    let repo: Arc<dyn PreviewRepo> = Arc::new(store.preview());
    let ports = injected.unwrap_or_else(|| PreviewPorts {
        listening: Arc::new(OsListeningPorts::new()),
        procs: Arc::new(SysinfoProcessInfo::new()),
        roots: Arc::new(AgentRootsFromAgents::new(deps.clone(), Arc::clone(agents))),
    });
    let service = PreviewService::new(
        deps.clone(),
        ports,
        Exclusions::new(Some(std::process::id()), []),
    );
    service.attach_screenshots(ScreenshotPorts {
        taker: Arc::new(ChromeScreenshotTaker::new(Arc::clone(&repo))),
        repo,
        device_name: crate::archive_deps::device_name(),
    });
    service
}

/// Starts the scan loop; it ends when shutdown is requested.
pub(super) fn start(preview: &Arc<PreviewService>, shutdown: &ShutdownHandle) {
    let preview = Arc::clone(preview);
    let shutdown = shutdown.clone();
    tokio::spawn(async move {
        preview.run(async move { shutdown.wait().await }).await;
    });
}
