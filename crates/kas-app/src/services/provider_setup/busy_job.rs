//! Shared ports and finish helpers for install / sign-in background jobs.

use super::install::ActiveInstall;
use super::shared_probe::ProviderChanges;
use crate::events::{AppEvent, EventBus};
use crate::ports::{
    CancelFlag, ProviderSetup, ProviderSetupState, ProviderSetupStatus, SecretStore, SettingsRepo,
    SetupFix, SetupProblem,
};
use crate::services::lock;
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type ProblemMap = HashMap<String, SetupProblem>;

/// Ports cloned from [`super::ProviderSetupService`] for a background job.
#[derive(Clone)]
pub(super) struct SharedJobPorts {
    pub(super) providers_root: PathBuf,
    pub(super) setup: Arc<dyn ProviderSetup>,
    pub(super) secrets: Arc<dyn SecretStore>,
    pub(super) settings: Arc<dyn SettingsRepo>,
    pub(super) bus: Arc<dyn EventBus>,
    pub(super) installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    pub(super) last_problems: Arc<Mutex<ProblemMap>>,
    pub(super) changes: Arc<ProviderChanges>,
}

/// Ports both install and sign-in background tasks need.
pub(super) struct BusyJobPorts {
    pub(super) provider: ProviderId,
    pub(super) cancel: CancelFlag,
    pub(super) shared: SharedJobPorts,
}

impl BusyJobPorts {
    pub(super) fn finish_ok(&self, status: ProviderSetupStatus) {
        self.clear_slot();
        lock(&self.shared.last_problems).remove(self.provider.as_str());
        self.shared.changes.note(&self.provider);
        self.shared
            .bus
            .publish(AppEvent::ProviderStateChanged { status });
    }

    pub(super) fn finish_problem(
        &self,
        mut status: ProviderSetupStatus,
        message: String,
        fix: SetupFix,
    ) {
        let problem = SetupProblem::new(message, fix);
        status.state = ProviderSetupState::Problem;
        status.problem = Some(problem.clone());
        status.install = None;
        status.sign_in = None;
        lock(&self.shared.last_problems).insert(self.provider.as_str().to_owned(), problem);
        self.shared
            .bus
            .publish(AppEvent::ProviderStateChanged { status });
    }

    pub(super) fn take_previous(&self) -> Option<ProviderSetupStatus> {
        lock(&self.shared.installs)
            .remove(self.provider.as_str())
            .map(|slot| slot.previous)
    }

    pub(super) fn clear_slot(&self) {
        lock(&self.shared.installs).remove(self.provider.as_str());
    }

    pub(super) fn publish_restored(&self, status: ProviderSetupStatus) {
        self.shared
            .bus
            .publish(AppEvent::ProviderStateChanged { status });
    }
}
