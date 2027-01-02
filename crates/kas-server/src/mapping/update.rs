//! App update types ↔ protocol DTOs.

use kas_app::{
    InstallMode as AppMode, UpdateOutcome as AppOutcome, UpdatePhase as AppPhase,
    UpdateProgress as AppProgress, UpdateResult as AppResult, UpdateSettings as AppSettings,
    UpdateStatus as AppStatus,
};
use kas_protocol::{
    AgentId, CannotInstall, InstallMode, UpdateOutcome, UpdatePhase, UpdateProgress, UpdateResult,
    UpdateSettings, UpdateStatus,
};

pub(crate) fn update_phase(phase: AppPhase) -> UpdatePhase {
    match phase {
        AppPhase::Idle => UpdatePhase::Idle,
        AppPhase::Checking => UpdatePhase::Checking,
        AppPhase::Available => UpdatePhase::Available,
        AppPhase::Downloading => UpdatePhase::Downloading,
        AppPhase::Ready => UpdatePhase::Ready,
        AppPhase::Draining => UpdatePhase::Draining,
        AppPhase::Applying => UpdatePhase::Applying,
    }
}

pub(crate) fn update_settings(settings: AppSettings) -> UpdateSettings {
    UpdateSettings {
        check: settings.check,
        install: match settings.install {
            AppMode::Manual => InstallMode::Manual,
            AppMode::WhenIdle => InstallMode::WhenIdle,
        },
    }
}

pub(crate) fn update_settings_in(settings: UpdateSettings) -> AppSettings {
    AppSettings {
        check: settings.check,
        install: match settings.install {
            InstallMode::Manual => AppMode::Manual,
            InstallMode::WhenIdle => AppMode::WhenIdle,
        },
    }
}

fn update_progress(progress: AppProgress) -> UpdateProgress {
    UpdateProgress {
        done_bytes: progress.done_bytes,
        total_bytes: progress.total_bytes,
    }
}

fn agent_ids(ids: &[kas_domain::AgentId]) -> Vec<AgentId> {
    ids.iter().map(|id| AgentId::new(id.to_string())).collect()
}

fn update_result(result: &AppResult) -> UpdateResult {
    UpdateResult {
        from: result.from.clone(),
        to: result.to.clone(),
        outcome: match &result.outcome {
            AppOutcome::Applied => UpdateOutcome::Applied,
            AppOutcome::RolledBack { reason } => UpdateOutcome::RolledBack {
                reason: reason.clone(),
            },
            AppOutcome::Failed { reason } => UpdateOutcome::Failed {
                reason: reason.clone(),
            },
        },
        at: result.at,
        not_resumed: agent_ids(&result.not_resumed),
    }
}

pub(crate) fn update_status(status: &AppStatus) -> UpdateStatus {
    UpdateStatus {
        current: status.current.clone(),
        phase: update_phase(status.phase),
        available: status.available.clone(),
        progress: status.progress.map(update_progress),
        can_install: status.can_install,
        cannot_install_reason: status.cannot_install_reason.clone(),
        cannot_install: status.cannot_install.map(cannot_install),
        waiting_for: agent_ids(&status.waiting_for),
        last_check_at: status.last_check_at,
        last_result: status.last_result.as_ref().map(update_result),
        settings: update_settings(status.settings),
        error: status.error.clone(),
    }
}

fn cannot_install(kind: kas_app::CannotInstall) -> CannotInstall {
    match kind {
        kas_app::CannotInstall::DevBuild => CannotInstall::DevBuild,
        kas_app::CannotInstall::ReadOnly => CannotInstall::ReadOnly,
        kas_app::CannotInstall::Disabled => CannotInstall::Disabled,
        kas_app::CannotInstall::Other => CannotInstall::Other,
    }
}
