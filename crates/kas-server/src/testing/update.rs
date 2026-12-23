//! Self-update service over scripted ports, for the live `/ui` harness.

use kas_app::testing::{
    FakeInstaller, FakeReleaseFeed, FakeStateFile, FakeUpdateSettings, FixedClock, UpdateLog,
};
use kas_app::{AgentService, DataService, UpdatePorts, UpdateService};
use std::cmp::Ordering;
use std::sync::Arc;
use time::OffsetDateTime;

/// The version the harness daemon reports as running.
pub const CURRENT_VERSION: &str = "1.1.0";

/// The self-update service and its scripted ports.
pub struct UpdateFakes {
    /// Scripted release feed.
    pub feed: Arc<FakeReleaseFeed>,
    /// Installer double that logs its calls.
    pub installer: Arc<FakeInstaller>,
    /// In-memory `update-state.json`.
    pub state: Arc<FakeStateFile>,
    /// Ordered call log shared by the doubles.
    pub log: UpdateLog,
    /// The service served by the harness.
    pub service: Arc<UpdateService>,
}

impl UpdateFakes {
    /// Every logged installer and state-file step so far, in order.
    #[must_use]
    pub fn installer_calls(&self) -> Vec<String> {
        self.log.lock().map_or_default(|log| log.clone())
    }
}

fn compare(left: &str, right: &str) -> Ordering {
    let parse = |v: &str| -> Vec<u64> { v.split('.').filter_map(|p| p.parse().ok()).collect() };
    parse(left).cmp(&parse(right))
}

/// Builds the service over fresh scripted ports.
#[must_use]
pub fn test_update_service(agents: &Arc<AgentService>, data: &Arc<DataService>) -> UpdateFakes {
    let log: UpdateLog = Arc::default();
    let feed = Arc::new(FakeReleaseFeed::new());
    let installer = Arc::new(FakeInstaller::new(Arc::clone(&log)));
    let state = Arc::new(FakeStateFile::new(Arc::clone(&log)));
    let ports = UpdatePorts {
        feed: Arc::clone(&feed) as _,
        installer: Arc::clone(&installer) as _,
        state: Arc::clone(&state) as _,
        settings: Arc::new(FakeUpdateSettings::new()) as _,
        clock: Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH)) as _,
    };
    let service = UpdateService::new(
        ports,
        Arc::clone(agents),
        Arc::clone(data),
        CURRENT_VERSION,
        compare,
    );
    UpdateFakes {
        feed,
        installer,
        state,
        log,
        service,
    }
}
