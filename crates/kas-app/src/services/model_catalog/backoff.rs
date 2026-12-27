//! Waits between automatic model discoveries that keep failing.

use crate::ports::{AccountLabel, ProviderSetupStatus, Timestamp};
use crate::services::lock;
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use time::Duration as TimeDuration;

/// Waits after the 1st, 2nd, ... failed discovery of a provider; the last value repeats.
const WAIT_MINUTES: [i64; 4] = [1, 5, 15, 60];

/// What a discovery ran with. When any of it differs, an earlier failure says nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DiscoveryInputs {
    changes: u64,
    version: Option<String>,
    binary: Option<PathBuf>,
    account: Option<AccountLabel>,
}

impl DiscoveryInputs {
    pub(super) fn new(status: &ProviderSetupStatus, changes: u64) -> Self {
        Self {
            changes,
            version: status.version.clone(),
            binary: status.binary.as_ref().map(|(path, _)| path.clone()),
            account: status.account.clone(),
        }
    }
}

struct Failure {
    inputs: DiscoveryInputs,
    count: usize,
    retry_at: Timestamp,
}

/// Failed discoveries by provider.
#[derive(Default)]
pub(super) struct DiscoveryBackoff(Mutex<HashMap<ProviderId, Failure>>);

impl DiscoveryBackoff {
    pub(super) fn waiting(
        &self,
        provider: &ProviderId,
        inputs: &DiscoveryInputs,
        now: Timestamp,
    ) -> bool {
        lock(&self.0)
            .get(provider)
            .is_some_and(|failure| failure.inputs == *inputs && now < failure.retry_at)
    }

    pub(super) fn failed(&self, provider: &ProviderId, inputs: DiscoveryInputs, now: Timestamp) {
        let mut failures = lock(&self.0);
        let count = failures
            .get(provider)
            .filter(|failure| failure.inputs == inputs)
            .map_or(0, |failure| failure.count)
            + 1;
        let minutes = WAIT_MINUTES[(count - 1).min(WAIT_MINUTES.len() - 1)];
        let retry_at = now + TimeDuration::minutes(minutes);
        failures.insert(
            provider.clone(),
            Failure {
                inputs,
                count,
                retry_at,
            },
        );
    }

    pub(super) fn clear(&self, provider: &ProviderId) {
        lock(&self.0).remove(provider);
    }
}
