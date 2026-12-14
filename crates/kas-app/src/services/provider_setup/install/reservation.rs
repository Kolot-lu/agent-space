//! Atomic busy-slot reservation for install / update / remove.

use crate::ports::{CancelFlag, InstallProgress, ProviderSetupStatus};
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Why a provider currently holds the busy slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BusyKind {
    /// Install or update (planning or running).
    Install,
    /// `remove` in progress.
    Remove,
}

/// In-flight install / remove tracked per provider.
pub(crate) struct ActiveInstall {
    pub(super) kind: BusyKind,
    pub(super) cancel: CancelFlag,
    pub(super) progress: Option<InstallProgress>,
    pub(super) previous: ProviderSetupStatus,
    pub(super) last_progress_emit: Option<Instant>,
}

impl ActiveInstall {
    pub(super) fn new(kind: BusyKind, cancel: CancelFlag, previous: ProviderSetupStatus) -> Self {
        Self {
            kind,
            cancel,
            progress: None,
            previous,
            last_progress_emit: None,
        }
    }
}

/// Removes the reserved busy slot on drop unless [`Self::disarm`] was called.
pub(super) struct BusyReservation {
    installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    provider: String,
    armed: bool,
}

impl BusyReservation {
    pub(super) fn try_begin(
        installs: &Arc<Mutex<HashMap<String, ActiveInstall>>>,
        provider: &ProviderId,
        kind: BusyKind,
        previous: ProviderSetupStatus,
    ) -> AppResult<(Self, CancelFlag)> {
        let cancel = CancelFlag::new();
        {
            let mut map = installs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if map.contains_key(provider.as_str()) {
                let message = match kind {
                    BusyKind::Install => {
                        format!("provider `{provider}` is already installing")
                    }
                    BusyKind::Remove => {
                        format!("provider `{provider}` is installing; cancel first")
                    }
                };
                return Err(AppError::Validation(message));
            }
            map.insert(
                provider.as_str().to_owned(),
                ActiveInstall::new(kind, cancel.clone(), previous),
            );
        }
        Ok((
            Self {
                installs: Arc::clone(installs),
                provider: provider.as_str().to_owned(),
                armed: true,
            },
            cancel,
        ))
    }

    /// Keeps the slot for the background job (or until `remove` finishes explicitly).
    pub(super) fn disarm(mut self) {
        self.armed = false;
    }
}

impl Drop for BusyReservation {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        self.installs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.provider);
    }
}
