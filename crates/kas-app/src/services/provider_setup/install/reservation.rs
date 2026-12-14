//! Atomic busy-slot reservation for install / update / remove / sign-in.

use crate::ports::{CancelFlag, InstallProgress, ProviderSetupStatus};
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Why a provider currently holds the busy slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BusyKind {
    /// Install or update (planning or running).
    Install,
    /// `remove` in progress.
    Remove,
    /// Browser sign-in in progress.
    SignIn,
}

/// In-flight install / remove / sign-in tracked per provider.
pub(crate) struct ActiveInstall {
    pub(crate) kind: BusyKind,
    pub(crate) cancel: CancelFlag,
    pub(crate) progress: Option<InstallProgress>,
    pub(crate) login_url: Option<String>,
    pub(crate) previous: ProviderSetupStatus,
    pub(crate) last_progress_emit: Option<Instant>,
}

impl ActiveInstall {
    pub(crate) fn new(kind: BusyKind, cancel: CancelFlag, previous: ProviderSetupStatus) -> Self {
        Self {
            kind,
            cancel,
            progress: None,
            login_url: None,
            previous,
            last_progress_emit: None,
        }
    }
}

/// Removes the reserved busy slot on drop unless [`Self::disarm`] was called.
pub(crate) struct BusyReservation {
    installs: Arc<Mutex<HashMap<String, ActiveInstall>>>,
    provider: String,
    armed: bool,
}

impl BusyReservation {
    pub(crate) fn try_begin(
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
            if let Some(existing) = map.get(provider.as_str()) {
                return Err(AppError::Validation(busy_message(
                    provider,
                    existing.kind,
                    kind,
                )));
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
    pub(crate) fn disarm(mut self) {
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

fn busy_message(provider: &ProviderId, existing: BusyKind, requested: BusyKind) -> String {
    match existing {
        BusyKind::Install => format!("provider `{provider}` is already installing"),
        BusyKind::SignIn if requested == BusyKind::SignIn => {
            format!("provider `{provider}` is already signing in")
        }
        BusyKind::SignIn => {
            format!("provider `{provider}` is signing in; cancel first")
        }
        BusyKind::Remove => {
            format!("provider `{provider}` is removing; try again shortly")
        }
    }
}
