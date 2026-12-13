//! Unit tests for [`SettingsService`] write-through behaviour.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::FakeSettingsRepo;
use kas_app::{AppError, SettingsRepo, SettingsService};
use kas_domain::{ModelChoice, ModelDefaults, ModelId, ProjectId, ProviderId, RoleName};
use std::sync::Arc;
use uuid::Uuid;

fn choice(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).expect("provider"),
        model: ModelId::new(model).expect("model"),
        reasoning_effort: None,
    }
}

fn sample_global() -> ModelDefaults {
    ModelDefaults {
        coordinator: choice("claude", "opus"),
        worker: choice("claude", "sonnet"),
    }
}

fn project_id(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(n))
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

async fn load(repo: Arc<FakeSettingsRepo>, global: ModelDefaults) -> SettingsService {
    SettingsService::load(repo, global).await.expect("load")
}

#[tokio::test]
async fn failed_write_leaves_cache_unchanged() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let service = load(Arc::clone(&repo), sample_global()).await;
    let project = project_id(1);
    repo.set_fail_writes(true);
    let err = service
        .set_global_defaults(ModelDefaults {
            coordinator: choice("fake", "bad"),
            worker: choice("fake", "bad"),
        })
        .await;
    assert!(matches!(err, Err(AppError::Storage(_))));
    assert_eq!(service.global_defaults(), sample_global());
    let err = service
        .set_project_defaults(
            project,
            Some(ModelDefaults {
                coordinator: choice("fake", "p"),
                worker: choice("fake", "p"),
            }),
        )
        .await;
    assert!(matches!(err, Err(AppError::Storage(_))));
    assert_eq!(service.project_defaults(project), None);
}

#[tokio::test]
async fn none_clears_project_defaults_and_role_overrides() {
    let service = load(Arc::new(FakeSettingsRepo::new()), sample_global()).await;
    let project = project_id(2);
    let frontend = role("frontend");
    service
        .set_project_defaults(
            project,
            Some(ModelDefaults {
                coordinator: choice("claude", "c"),
                worker: choice("claude", "w"),
            }),
        )
        .await
        .expect("project");
    service
        .set_role_override(project, frontend.clone(), Some(choice("cursor", "role")))
        .await
        .expect("role");
    service
        .set_project_defaults(project, None)
        .await
        .expect("clear project");
    service
        .set_role_override(project, frontend.clone(), None)
        .await
        .expect("clear role");
    assert_eq!(service.project_defaults(project), None);
    assert_eq!(service.role_override(project, &frontend), None);
    assert_eq!(
        service.resolve(false, project, &frontend, None),
        choice("claude", "sonnet")
    );
}

#[tokio::test]
async fn resolve_uses_loaded_data() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let project = project_id(3);
    repo.save_global(&ModelDefaults {
        coordinator: choice("fake", "stored-coord"),
        worker: choice("fake", "stored-worker"),
    })
    .await
    .expect("global");
    repo.save_project(
        project,
        Some(&ModelDefaults {
            coordinator: choice("cursor", "p-coord"),
            worker: choice("cursor", "p-worker"),
        }),
    )
    .await
    .expect("project");
    repo.save_role(project, &role("frontend"), Some(&choice("claude", "role")))
        .await
        .expect("role");
    let service = SettingsService::load(repo, sample_global())
        .await
        .expect("load");
    assert_eq!(
        service.resolve(false, project, &role("frontend"), None),
        choice("claude", "role")
    );
    assert_eq!(
        service.resolve(true, project_id(99), &role("lead"), None),
        choice("fake", "stored-coord")
    );
}

#[tokio::test]
async fn role_overrides_sorted_by_name() {
    let service = load(Arc::new(FakeSettingsRepo::new()), sample_global()).await;
    let project = project_id(4);
    service
        .set_role_override(project, role("zeta"), Some(choice("fake", "z")))
        .await
        .expect("zeta");
    service
        .set_role_override(project, role("alpha"), Some(choice("fake", "a")))
        .await
        .expect("alpha");
    let overrides = service.role_overrides(project);
    assert_eq!(
        overrides
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha", "zeta"]
    );
}

#[tokio::test]
async fn cascade_resolve_over_scopes() {
    let service = load(Arc::new(FakeSettingsRepo::new()), sample_global()).await;
    let project = project_id(5);
    let frontend = role("frontend");
    service
        .set_project_defaults(
            project,
            Some(ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("claude", "project-worker"),
            }),
        )
        .await
        .expect("project");
    service
        .set_role_override(
            project,
            frontend.clone(),
            Some(choice("cursor", "role-model")),
        )
        .await
        .expect("role");
    assert_eq!(
        service.resolve(false, project, &frontend, None),
        choice("cursor", "role-model")
    );
    let agent = choice("fake", "agent-model");
    assert_eq!(
        service.resolve(false, project, &frontend, Some(&agent)),
        agent
    );
}
