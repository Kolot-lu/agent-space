//! Maps a detection probe plus the stored choice and API key into a card state.
//!
//! `api_key` is `None` while the vault is still opening: the card is built as if no key were
//! stored and marked `checking` where a key would change it.

use super::path_is_app_managed;
use crate::ports::{
    AdapterDownload, AuthMethod, BinarySource, ProviderSetupState, ProviderSetupStatus, SetupFix,
    SetupProblem,
};
use kas_domain::ProviderId;
use std::path::Path;

pub(super) fn classify_setup(
    provider: ProviderId,
    observed: &ProviderSetupStatus,
    chosen: Option<&Path>,
    api_key: Option<bool>,
    providers_root: &Path,
    lacks_adapter: bool,
) -> ProviderSetupStatus {
    let mut status = build(
        provider,
        observed,
        chosen,
        api_key.unwrap_or(false),
        providers_root,
    );
    status.checking = api_key.is_none() && status.state == ProviderSetupState::NeedsSignIn;
    if lacks_adapter {
        need_adapter(&mut status);
    }
    status
}

/// A found CLI keeps its state, so the card can offer to use it and download in one step.
/// A chosen one becomes a problem: every app version can show it, and none reads it as ready.
fn need_adapter(status: &mut ProviderSetupStatus) {
    match status.state {
        ProviderSetupState::Found => {}
        ProviderSetupState::Ready | ProviderSetupState::NeedsSignIn => {
            status.state = ProviderSetupState::Problem;
            status.checking = false;
            status.problem = Some(SetupProblem {
                fix_command: Some("kas provider install claude".to_owned()),
                ..SetupProblem::new(
                    "KAS still has to download the adapter it starts Claude Code with.",
                    SetupFix::Other,
                )
            });
        }
        _ => return,
    }
    status.adapter_download = Some(AdapterDownload { bytes: None });
}

fn build(
    provider: ProviderId,
    observed: &ProviderSetupStatus,
    chosen: Option<&Path>,
    has_api_key: bool,
    providers_root: &Path,
) -> ProviderSetupStatus {
    let mut status = ProviderSetupStatus::empty(provider, ProviderSetupState::NotInstalled);
    let Some(path) = chosen else {
        return unselected(status, observed, has_api_key);
    };
    status.binary = Some((
        path.to_path_buf(),
        source_for(path, observed, providers_root),
    ));
    status.version.clone_from(&observed.version);
    status.account.clone_from(&observed.account);
    status.problem.clone_from(&observed.problem);
    if observed.problem.is_some() {
        status.state = ProviderSetupState::Problem;
        status.auth = api_key_auth(has_api_key);
        status.found = observed
            .found
            .iter()
            .filter(|(candidate, _)| candidate != path)
            .cloned()
            .collect();
        route_problem(&mut status);
        return status;
    }
    if has_api_key {
        status.state = ProviderSetupState::Ready;
        status.auth = Some(AuthMethod::ApiKey);
        return status;
    }
    if observed.auth == Some(AuthMethod::Subscription) {
        status.state = ProviderSetupState::Ready;
        status.auth = Some(AuthMethod::Subscription);
        return status;
    }
    status.state = ProviderSetupState::NeedsSignIn;
    status
}

/// Decides what fixes a program that is missing or does not start, from facts only: who owns
/// the file and whether another copy was found. A program KAS manages is installed again; one
/// the user installed is never overwritten, so a found copy is used or a KAS copy is installed.
pub(super) fn route_problem(status: &mut ProviderSetupStatus) {
    let Some(problem) = status.problem.as_mut() else {
        return;
    };
    if !problem.fix.replaces_program() {
        return;
    }
    let owned = status
        .binary
        .as_ref()
        .is_some_and(|(_, source)| *source == BinarySource::AppManaged);
    problem.fix = if owned {
        SetupFix::Reinstall
    } else if status.found.is_empty() {
        SetupFix::InstallCopy
    } else {
        SetupFix::UseFound
    };
}

fn unselected(
    mut status: ProviderSetupStatus,
    observed: &ProviderSetupStatus,
    has_api_key: bool,
) -> ProviderSetupStatus {
    status.auth = api_key_auth(has_api_key);
    if observed.found.is_empty() {
        status.state = ProviderSetupState::NotInstalled;
        return status;
    }
    status.state = ProviderSetupState::Found;
    status.found.clone_from(&observed.found);
    status
}

fn source_for(path: &Path, observed: &ProviderSetupStatus, providers_root: &Path) -> BinarySource {
    if path_is_app_managed(path, providers_root) {
        return BinarySource::AppManaged;
    }
    observed
        .found
        .iter()
        .find(|(candidate, _)| candidate == path)
        .map_or(BinarySource::UserInstall, |(_, source)| *source)
}

fn api_key_auth(has_api_key: bool) -> Option<AuthMethod> {
    has_api_key.then_some(AuthMethod::ApiKey)
}
