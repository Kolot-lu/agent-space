//! `ProjectService` identity update / undo / coordinator switch tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{RecordingEventBus, monogram_new_project, rejecting_memory_deps};
use kas_app::{AppError, AppEvent, Deps, EditOrigin, ProjectService};
use kas_domain::{IconColor, Project, ProjectDescription, ProjectIcon, ProjectName, ProjectPatch};
use std::sync::Arc;

struct Fixture {
    projects: ProjectService,
    deps: Deps,
    bus: Arc<RecordingEventBus>,
    dir: tempfile::TempDir,
    created: Project,
}

async fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(Arc::clone(&bus) as _);
    let projects = ProjectService::new(deps.clone());
    let dir = tempfile::tempdir().unwrap();
    let created = projects
        .create(monogram_new_project("Demo", dir.path().to_path_buf()))
        .await
        .unwrap();
    Fixture {
        projects,
        deps,
        bus,
        dir,
        created,
    }
}

async fn rename(
    projects: &ProjectService,
    id: kas_domain::ProjectId,
    name: &str,
    by: EditOrigin,
) -> Project {
    projects
        .update(
            id,
            ProjectPatch {
                name: Some(ProjectName::new(name).unwrap()),
                ..ProjectPatch::default()
            },
            by,
        )
        .await
        .unwrap()
}

async fn coord_rename_then_lock(fx: &Fixture, name: &str) {
    rename(&fx.projects, fx.created.id(), name, EditOrigin::Coordinator).await;
    fx.projects
        .set_coordinator_can_edit_identity(fx.created.id(), false)
        .await
        .unwrap();
}

#[tokio::test]
async fn update_patch_fields_and_clear_description() {
    let fx = fixture().await;
    let updated = fx
        .projects
        .update(
            fx.created.id(),
            ProjectPatch {
                name: Some(ProjectName::new("Renamed").unwrap()),
                description: Some(Some(ProjectDescription::new("hello").unwrap())),
                icon: Some(ProjectIcon::emoji("🚀", IconColor::Blue).unwrap()),
                storage_path: None,
            },
            EditOrigin::User,
        )
        .await
        .unwrap();
    assert_eq!(updated.name().as_str(), "Renamed");
    assert_eq!(
        updated.description().map(ProjectDescription::as_str),
        Some("hello")
    );
    assert!(matches!(updated.icon(), ProjectIcon::Emoji { .. }));
    let cleared = fx
        .projects
        .update(
            fx.created.id(),
            ProjectPatch {
                description: Some(None),
                ..ProjectPatch::default()
            },
            EditOrigin::User,
        )
        .await
        .unwrap();
    assert!(cleared.description().is_none());
}

#[tokio::test]
async fn coordinator_edit_saves_undo_user_clears_it() {
    let fx = fixture().await;
    rename(
        &fx.projects,
        fx.created.id(),
        "ByCoord",
        EditOrigin::Coordinator,
    )
    .await;
    assert!(
        fx.bus
            .published()
            .iter()
            .any(|e| matches!(e, AppEvent::ProjectIdentityChangedByCoordinator { .. }))
    );
    let restored = fx
        .projects
        .undo_identity(fx.created.id(), EditOrigin::User)
        .await
        .unwrap();
    assert_eq!(restored.name().as_str(), "Demo");
    let err = fx
        .projects
        .undo_identity(fx.created.id(), EditOrigin::User)
        .await
        .expect_err("no undo");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project_identity_undo",
            ..
        }
    ));
    rename(
        &fx.projects,
        fx.created.id(),
        "ByCoord2",
        EditOrigin::Coordinator,
    )
    .await;
    rename(&fx.projects, fx.created.id(), "ByUser", EditOrigin::User).await;
    let err = fx
        .projects
        .undo_identity(fx.created.id(), EditOrigin::User)
        .await
        .expect_err("cleared");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project_identity_undo",
            ..
        }
    ));
}

#[tokio::test]
async fn coordinator_switch_off_blocks_coord_user_ok() {
    let fx = fixture().await;
    fx.projects
        .set_coordinator_can_edit_identity(fx.created.id(), false)
        .await
        .unwrap();
    let err = fx
        .projects
        .update(
            fx.created.id(),
            ProjectPatch {
                name: Some(ProjectName::new("Nope").unwrap()),
                ..ProjectPatch::default()
            },
            EditOrigin::Coordinator,
        )
        .await
        .expect_err("blocked");
    assert!(matches!(
        err,
        AppError::Validation(msg)
            if msg.contains("The user turned off coordinator edits for name, icon and description.")
    ));
    let updated = rename(&fx.projects, fx.created.id(), "UserOk", EditOrigin::User).await;
    assert_eq!(updated.name().as_str(), "UserOk");
}

#[tokio::test]
async fn undo_origin_when_coordinator_switch_is_off() {
    let user_fx = fixture().await;
    coord_rename_then_lock(&user_fx, "CoordName").await;
    let user_restored = user_fx
        .projects
        .undo_identity(user_fx.created.id(), EditOrigin::User)
        .await
        .expect("user undo");
    assert_eq!(user_restored.name().as_str(), "Demo");
    let coord_fx = fixture().await;
    coord_rename_then_lock(&coord_fx, "CoordAgain").await;
    let refused = coord_fx
        .projects
        .undo_identity(coord_fx.created.id(), EditOrigin::Coordinator)
        .await
        .expect_err("coord undo");
    assert!(matches!(
        refused,
        AppError::Validation(msg)
            if msg.contains("The user turned off coordinator edits for name, icon and description.")
    ));
}

#[tokio::test]
async fn delete_clears_assets_and_undo() {
    let fx = fixture().await;
    rename(
        &fx.projects,
        fx.created.id(),
        "ByCoord",
        EditOrigin::Coordinator,
    )
    .await;
    let source = fx.dir.path().join("icon.png");
    std::fs::write(&source, b"png-bytes").unwrap();
    fx.projects
        .set_icon_image(fx.created.id(), &source)
        .await
        .unwrap();
    let id = fx.created.id();
    fx.deps
        .project_assets
        .remove_project_assets(id)
        .await
        .unwrap();
    fx.deps.identity_undo.clear(id).await.unwrap();
    fx.deps.projects.delete_data(id).await.unwrap();
    let err = fx.projects.get(id).await.expect_err("gone");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}
