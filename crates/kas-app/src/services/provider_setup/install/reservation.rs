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

/// Reads a busy slot of `kind`, or returns the shared "not busy" validation error.
pub(crate) fn with_busy_slot<R>(
    installs: &Mutex<HashMap<String, ActiveInstall>>,
    provider: &ProviderId,
    kind: BusyKind,
    f: impl FnOnce(&ActiveInstall) -> AppResult<R>,
) -> AppResult<R> {
    map_busy_slot(installs, provider, kind, f)
        .unwrap_or_else(|| Err(not_busy_error(provider, kind)))
}

/// Maps a busy slot of `kind` when present; returns `None` when missing or wrong kind.
pub(crate) fn map_busy_slot<R>(
    installs: &Mutex<HashMap<String, ActiveInstall>>,
    provider: &ProviderId,
    kind: BusyKind,
    f: impl FnOnce(&ActiveInstall) -> R,
) -> Option<R> {
    let map = installs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let slot = map.get(provider.as_str())?;
    if slot.kind != kind {
        return None;
    }
    Some(f(slot))
}

/// Cancels an in-flight busy slot of `kind` and returns its previous snapshot.
pub(crate) fn cancel_busy(
    installs: &Mutex<HashMap<String, ActiveInstall>>,
    provider: &ProviderId,
    kind: BusyKind,
) -> AppResult<ProviderSetupStatus> {
    with_busy_slot(installs, provider, kind, |slot| {
        slot.cancel.cancel();
        Ok(slot.previous.clone())
    })
}

fn not_busy_error(provider: &ProviderId, kind: BusyKind) -> AppError {
    let verb = match kind {
        BusyKind::Install => "installing",
        BusyKind::SignIn => "signing in",
        BusyKind::Remove => "removing",
    };
    AppError::Validation(format!("provider `{provider}` is not {verb}"))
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
