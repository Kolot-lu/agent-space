//! Provider setup snapshots: application types to wire DTOs.

use kas_app::{
    AccountLabel as AppAccount, AuthMethod as AppAuth, BinarySource as AppSource,
    InstallProgress as AppProgress, InstallStep as AppStep, ProviderSetupState as AppState,
    ProviderSetupStatus as AppStatus, SetupFix as AppFix, SetupProblem as AppProblem,
    SignInProgress as AppSignIn,
};
use kas_protocol::{
    AccountLabel, AdapterDownload, AuthMethod, BinarySource, InstallProgress, InstallStep,
    ProviderBinary, ProviderSetupState, ProviderSetupStatus, SetupFix, SetupProblem,
    SignInProgress,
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
        install: status.install.as_ref().map(install_progress),
        sign_in: status.sign_in.as_ref().map(sign_in_progress),
        checking: status.checking,
        adapter_download: status.adapter_download.map(|download| AdapterDownload {
            bytes: download.bytes,
        }),
    }
}

/// Maps install progress onto the wire DTO.
#[must_use]
pub(crate) fn install_progress(progress: &AppProgress) -> InstallProgress {
    InstallProgress {
        step: install_step(progress.step),
        done_bytes: progress.done_bytes,
        total_bytes: progress.total_bytes,
    }
}

fn sign_in_progress(progress: &AppSignIn) -> SignInProgress {
    SignInProgress {
        login_url: progress.login_url.clone(),
    }
}

fn setup_state(state: AppState) -> ProviderSetupState {
    match state {
        AppState::NotInstalled => ProviderSetupState::NotInstalled,
        AppState::Found => ProviderSetupState::Found,
        AppState::Installing => ProviderSetupState::Installing,
        AppState::SigningIn => ProviderSetupState::SigningIn,
        AppState::NeedsSignIn => ProviderSetupState::NeedsSignIn,
        AppState::Ready => ProviderSetupState::Ready,
        AppState::Problem => ProviderSetupState::Problem,
    }
}

fn install_step(step: AppStep) -> InstallStep {
    match step {
        AppStep::Download => InstallStep::Download,
        AppStep::Verify => InstallStep::Verify,
        AppStep::Unpack => InstallStep::Unpack,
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
        fix: match problem.fix {
            AppFix::SignIn => SetupFix::SignIn,
            AppFix::Reinstall => SetupFix::Reinstall,
            AppFix::InstallCopy => SetupFix::InstallCopy,
            AppFix::UseFound => SetupFix::UseFound,
            AppFix::InstallFailed => SetupFix::InstallFailed,
            AppFix::Other => SetupFix::Other,
        },
        fix_command: problem.fix_command.clone(),
    }
}
