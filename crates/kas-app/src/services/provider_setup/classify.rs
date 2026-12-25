//! Maps a detection probe plus the stored choice and API key into a card state.
//!
//! `api_key` is `None` while the vault is still opening: the card is built as if no key were
//! stored and marked `checking` where a key would change it.

use super::path_is_app_managed;
use crate::ports::{AuthMethod, BinarySource, ProviderSetupState, ProviderSetupStatus};
use kas_domain::ProviderId;
use std::path::Path;

pub(super) fn classify_setup(
    provider: ProviderId,
    observed: &ProviderSetupStatus,
    chosen: Option<&Path>,
    api_key: Option<bool>,
    providers_root: &Path,
) -> ProviderSetupStatus {
    let mut status = build(
        provider,
        observed,
        chosen,
        api_key.unwrap_or(false),
        providers_root,
    );
    status.checking = api_key.is_none() && status.state == ProviderSetupState::NeedsSignIn;
    status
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
