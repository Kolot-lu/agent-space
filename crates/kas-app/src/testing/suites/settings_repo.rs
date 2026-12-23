//! Behaviour suite for [`SettingsRepo`].

use crate::ports::{
    Clock, IdGen, LiveCap, ProjectRepo, SessionPolicy, SettingsRepo, StoredSettings,
};
use crate::testing::suites::helpers::unwrap_ok;
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::{
    ModelChoice, ModelDefaults, ModelId, Project, ProjectId, ProjectName, ProviderId,
    ReasoningEffort, RoleName,
};
use std::path::PathBuf;
use time::OffsetDateTime;

/// Runs the generic [`SettingsRepo`] checks against `settings`.
///
/// `projects` is used to insert a real project row so SQLite foreign keys succeed.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(projects: &dyn ProjectRepo, settings: &dyn SettingsRepo) {
    check_global_round_trip(settings).await;
    check_session_policy_round_trip(settings).await;
    let Some(project) = insert_project(projects).await else {
        return;
    };
    check_scoped_round_trip(settings, project).await;
    check_overwrite_and_delete(settings, project).await;
    check_provider_binary_round_trip(settings).await;
}

/// Checks that deleting a project cascades to its settings rows.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run_project_delete_cascade(projects: &dyn ProjectRepo, settings: &dyn SettingsRepo) {
    let Some(project_id) = insert_project(projects).await else {
        return;
    };
    let Some(defaults) = defaults("claude", "c", "claude", "w") else {
        return;
    };
    assert!(
        settings
            .save_project(project_id, Some(&defaults))
            .await
            .is_ok()
    );
    let Some(role) = unwrap_ok(RoleName::new("core")) else {
        return;
    };
    let Some(role_choice) = choice("fake", "r", None) else {
        return;
    };
    assert!(
        settings
            .save_role(project_id, &role, Some(&role_choice))
            .await
            .is_ok()
    );
    let Some(last) = choice("fake", "l", None) else {
        return;
    };
    assert!(settings.save_last_used(project_id, &last).await.is_ok());
    assert!(projects.delete(project_id).await.is_ok());
    let Some(loaded) = unwrap_ok(settings.load().await) else {
        return;
    };
    assert_empty_project_scopes(&loaded);
    assert_eq!(loaded.last_used, Vec::new());
}

fn assert_empty_project_scopes(loaded: &StoredSettings) {
    assert_eq!(loaded.projects, Vec::new());
    assert_eq!(loaded.roles, Vec::new());
}

fn assert_project_scope(
    loaded: &StoredSettings,
    project: ProjectId,
    defaults: &ModelDefaults,
    role: &RoleName,
    role_choice: &ModelChoice,
    last: &ModelChoice,
) {
    assert_eq!(&loaded.projects, &[(project, defaults.clone())]);
    assert_eq!(
        &loaded.roles,
        &[(project, role.clone(), role_choice.clone())]
    );
    assert_eq!(&loaded.last_used, &[(project, last.clone())]);
}

async fn check_session_policy_round_trip(settings: &dyn SettingsRepo) {
    assert_eq!(unwrap_ok(settings.load_session_policy().await), Some(None));
    for policy in [
        SessionPolicy::default(),
        SessionPolicy {
            worker_idle_minutes: 0,
            coordinator_idle_minutes: 120,
            sleep_on_task_done: false,
            live_cap: LiveCap::Manual { cap: 4 },
        },
    ] {
        assert!(settings.save_session_policy(&policy).await.is_ok());
        assert_eq!(
            unwrap_ok(settings.load_session_policy().await),
            Some(Some(policy))
        );
    }
}

async fn check_provider_binary_round_trip(settings: &dyn SettingsRepo) {
    let Some(provider) = unwrap_ok(ProviderId::new("claude")) else {
        return;
    };
    let Some(missing) = unwrap_ok(settings.provider_binary(&provider).await) else {
        return;
    };
    assert!(missing.is_none());
    let path = PathBuf::from("/opt/kas/claude");
    assert!(
        settings
            .save_provider_binary(&provider, &path)
            .await
            .is_ok()
    );
    let Some(stored) = unwrap_ok(settings.provider_binary(&provider).await) else {
        return;
    };
    assert_eq!(stored.as_deref(), Some(path.as_path()));
    let replacement = PathBuf::from("/opt/kas/claude-next");
    assert!(
        settings
            .save_provider_binary(&provider, &replacement)
            .await
            .is_ok()
    );
    let Some(loaded) = unwrap_ok(settings.load().await) else {
        return;
    };
    assert!(
        loaded
            .provider_binaries
            .iter()
            .any(|(id, stored_path)| id == &provider && stored_path == &replacement)
    );
}

async fn check_global_round_trip(settings: &dyn SettingsRepo) {
    let empty = settings.load().await;
    assert!(matches!(
        empty,
        Ok(ref stored) if *stored == StoredSettings::default()
    ));
    let Some(global) = defaults("claude", "opus", "claude", "sonnet") else {
        return;
    };
    assert!(settings.save_global(&global).await.is_ok());
    let loaded = unwrap_ok(settings.load().await);
    assert_eq!(loaded.as_ref().and_then(|s| s.global.clone()), Some(global));
    let Some(overwritten) = defaults("cursor", "composer", "fake", "worker") else {
        return;
    };
    assert!(settings.save_global(&overwritten).await.is_ok());
    let loaded = unwrap_ok(settings.load().await);
    assert_eq!(
        loaded.as_ref().and_then(|s| s.global.clone()),
        Some(overwritten)
    );
}

async fn check_scoped_round_trip(settings: &dyn SettingsRepo, project: ProjectId) {
    let Some(project_defaults) = defaults("claude", "p-coord", "claude", "p-worker") else {
        return;
    };
    assert!(
        settings
            .save_project(project, Some(&project_defaults))
            .await
            .is_ok()
    );
    let Some(role) = unwrap_ok(RoleName::new("frontend")) else {
        return;
    };
    let Some(role_choice) = choice("cursor", "role-model", Some("high")) else {
        return;
    };
    assert!(
        settings
            .save_role(project, &role, Some(&role_choice))
            .await
            .is_ok()
    );
    let Some(last) = choice("fake", "last", None) else {
        return;
    };
    assert!(settings.save_last_used(project, &last).await.is_ok());
    let Some(loaded) = unwrap_ok(settings.load().await) else {
        return;
    };
    assert_project_scope(
        &loaded,
        project,
        &project_defaults,
        &role,
        &role_choice,
        &last,
    );
}

async fn check_overwrite_and_delete(settings: &dyn SettingsRepo, project: ProjectId) {
    let Some(project_overwrite) = defaults("fake", "pc", "fake", "pw") else {
        return;
    };
    assert!(
        settings
            .save_project(project, Some(&project_overwrite))
            .await
            .is_ok()
    );
    let Some(role) = unwrap_ok(RoleName::new("frontend")) else {
        return;
    };
    let Some(role_overwrite) = choice("claude", "new-role", None) else {
        return;
    };
    assert!(
        settings
            .save_role(project, &role, Some(&role_overwrite))
            .await
            .is_ok()
    );
    let Some(last_overwrite) = choice("claude", "newer-last", Some("low")) else {
        return;
    };
    assert!(
        settings
            .save_last_used(project, &last_overwrite)
            .await
            .is_ok()
    );
    let Some(loaded) = unwrap_ok(settings.load().await) else {
        return;
    };
    assert_project_scope(
        &loaded,
        project,
        &project_overwrite,
        &role,
        &role_overwrite,
        &last_overwrite,
    );
    assert!(settings.save_project(project, None).await.is_ok());
    assert!(settings.save_role(project, &role, None).await.is_ok());
    let Some(cleared) = unwrap_ok(settings.load().await) else {
        return;
    };
    assert_empty_project_scopes(&cleared);
    assert_eq!(cleared.last_used.len(), 1);
}

async fn insert_project(projects: &dyn ProjectRepo) -> Option<ProjectId> {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);
    let project = ProjectId::from_uuid(ids.next_uuid());
    let name = unwrap_ok(ProjectName::new("Settings"))?;
    assert!(
        projects
            .save(&Project::new(project, name, clock.now()))
            .await
            .is_ok()
    );
    Some(project)
}

fn defaults(
    coord_provider: &str,
    coord_model: &str,
    worker_provider: &str,
    worker_model: &str,
) -> Option<ModelDefaults> {
    Some(ModelDefaults {
        coordinator: choice(coord_provider, coord_model, None)?,
        worker: choice(worker_provider, worker_model, None)?,
    })
}

fn choice(provider: &str, model: &str, effort: Option<&str>) -> Option<ModelChoice> {
    let provider = unwrap_ok(ProviderId::new(provider))?;
    let model = unwrap_ok(ModelId::new(model))?;
    let reasoning_effort = match effort {
        None => None,
        Some(value) => Some(unwrap_ok(ReasoningEffort::new(value))?),
    };
    Some(ModelChoice {
        provider,
        model,
        reasoning_effort,
    })
}
