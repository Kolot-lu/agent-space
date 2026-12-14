//! Provider setup snapshots: application types to wire DTOs.

use kas_app::{
    AccountLabel as AppAccount, AuthMethod as AppAuth, BinarySource as AppSource,
    ProviderSetupState as AppState, ProviderSetupStatus as AppStatus, SetupProblem as AppProblem,
};
use kas_protocol::{
    AccountLabel, AuthMethod, BinarySource, ProviderBinary, ProviderSetupState,
    ProviderSetupStatus, SetupProblem,
};

/// Maps a setup snapshot. Paths become strings. The API key is not part of the snapshot.
#[must_use]
pub(crate) fn provider_setup_status(status: &AppStatus) -> ProviderSetupStatus {
    ProviderSetupStatus {
        provider: status.provider.as_str().to_owned(),
        state: setup_state(status.state),
        version: status.version.clone(),
        binary: status.binary.as_ref().map(|(path, source)| ProviderBinary {
            path: path.display().to_string(),
            source: binary_source(*source),
        }),
        found: status
            .found
            .iter()
            .map(|(path, source)| ProviderBinary {
                path: path.display().to_string(),
                source: binary_source(*source),
            })
            .collect(),
        auth: status.auth.map(auth_method),
        account: status.account.as_ref().map(account_label),
        problem: status.problem.as_ref().map(setup_problem),
    }
}

fn setup_state(state: AppState) -> ProviderSetupState {
    match state {
        AppState::NotInstalled => ProviderSetupState::NotInstalled,
        AppState::Found => ProviderSetupState::Found,
        AppState::NeedsSignIn => ProviderSetupState::NeedsSignIn,
        AppState::Ready => ProviderSetupState::Ready,
        AppState::Problem => ProviderSetupState::Problem,
    }
}

fn binary_source(source: AppSource) -> BinarySource {
    match source {
        AppSource::AppManaged => BinarySource::AppManaged,
        AppSource::UserInstall => BinarySource::UserInstall,
        AppSource::DesktopBundle => BinarySource::DesktopBundle,
    }
}

fn auth_method(method: AppAuth) -> AuthMethod {
    match method {
        AppAuth::Subscription => AuthMethod::Subscription,
        AppAuth::ApiKey => AuthMethod::ApiKey,
    }
}

fn account_label(label: &AppAccount) -> AccountLabel {
    AccountLabel {
        email: label.email.clone(),
        plan: label.plan.clone(),
    }
}

fn setup_problem(problem: &AppProblem) -> SetupProblem {
    SetupProblem {
        message: problem.message.clone(),
        fix_command: problem.fix_command.clone(),
    }
}
