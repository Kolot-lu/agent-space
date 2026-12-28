//! Overlay snapshots shown while install / sign-in hold the busy slot.

use crate::ports::{
    InstallProgress, InstallStep, ProviderSetupState, ProviderSetupStatus, SignInProgress,
};
use kas_domain::ProviderId;

/// Empty snapshot used as a reservation placeholder before assemble completes.
pub(super) fn placeholder_status(provider: &ProviderId) -> ProviderSetupStatus {
    base_status(provider, ProviderSetupState::NotInstalled, None, None, None)
}

/// Installing overlay seeded from the previous assemble snapshot.
pub(super) fn installing_status(
    provider: &ProviderId,
    previous: &ProviderSetupStatus,
) -> ProviderSetupStatus {
    base_status(
        provider,
        ProviderSetupState::Installing,
        Some(previous),
        Some(InstallProgress {
            step: InstallStep::Download,
            done_bytes: 0,
            total_bytes: None,
        }),
        None,
    )
}

/// Signing-in overlay seeded from the previous assemble snapshot.
pub(super) fn signing_in_status(
    provider: &ProviderId,
    previous: &ProviderSetupStatus,
    login_url: Option<String>,
) -> ProviderSetupStatus {
    base_status(
        provider,
        ProviderSetupState::SigningIn,
        Some(previous),
        None,
        Some(SignInProgress { login_url }),
    )
}

fn base_status(
    provider: &ProviderId,
    state: ProviderSetupState,
    previous: Option<&ProviderSetupStatus>,
    install: Option<InstallProgress>,
    sign_in: Option<SignInProgress>,
) -> ProviderSetupStatus {
    ProviderSetupStatus {
        adapter_download: previous.and_then(|status| status.adapter_download),
        provider: provider.clone(),
        state,
        version: previous.and_then(|status| status.version.clone()),
        binary: previous.and_then(|status| status.binary.clone()),
        found: Vec::new(),
        auth: previous.and_then(|status| status.auth),
        account: previous.and_then(|status| status.account.clone()),
        problem: None,
        install,
        sign_in,
        checking: false,
    }
}
