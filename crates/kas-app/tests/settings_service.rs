//! Unit tests for [`SettingsService`] write-through behaviour.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{choice, load, load_with_bus, project_id, role, sample_global};
use kas_app::testing::{FakeSettingsRepo, RecordingEventBus};
use kas_app::{AppError, AppEvent, SettingsRepo, resolve_model};
use kas_domain::ModelDefaults;
use std::sync::Arc;

#[test]
fn agent_override_wins() {
    let global = ModelDefaults {
        coordinator: choice("claude", "opus"),
        worker: choice("claude", "sonnet"),
    };
    let agent = choice("cursor", "composer");
    let got = resolve_model(false, Some(&agent), None, None, &global);
    assert_eq!(got, agent);
}

#[test]
fn falls_through_to_global_worker() {
    let global = ModelDefaults {
        coordinator: choice("claude", "opus"),
        worker: choice("fake", "fake-model"),
    };
    let got = resolve_model(false, None, None, None, &global);
    assert_eq!(got.provider.as_str(), "fake");
}

#[tokio::test]
async fn failed_write_leaves_cache_unchanged() {
    let repo = Arc::new(FakeSettingsRepo::new());
    let bus = Arc::new(RecordingEventBus::new());
    let service = load_with_bus(Arc::clone(&repo), sample_global(), Arc::clone(&bus)).await;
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
    assert!(bus.published().is_empty(), "failed writes must not publish");
}

#[tokio::test]
async fn successful_writes_publish_model_settings_changed_once() {
    let bus = Arc::new(RecordingEventBus::new());
    let service = load_with_bus(
        Arc::new(FakeSettingsRepo::new()),
        sample_global(),
        Arc::clone(&bus),
    )
    .await;
    let project = project_id(10);
    service
        .set_global_defaults(ModelDefaults {
            coordinator: choice("claude", "opus"),
            worker: choice("claude", "haiku"),
        })
        .await
        .expect("global write");
    service
        .set_project_defaults(
            project,
            Some(ModelDefaults {
                coordinator: choice("claude", "project-coord"),
                worker: choice("claude", "project-worker"),
            }),
        )
        .await
        .expect("project write");
    service
        .set_role_override(
            project,
            role("frontend"),
            Some(choice("cursor", "role-model")),
        )
        .await
        .expect("role write");
    service
        .record_last_used(project, choice("fake", "agent-model"))
        .await
        .expect("last-used write");
    let scopes: Vec<_> = bus
        .published()
        .into_iter()
        .filter_map(|event| match event {
            AppEvent::ModelSettingsChanged { project: scope } => Some(scope),
            _ => None,
        })
        .collect();
    assert_eq!(scopes.as_slice(), &[None, Some(project), Some(project)]);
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
    let service = load(repo, sample_global()).await;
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
