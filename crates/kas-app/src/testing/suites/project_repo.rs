//! Behaviour suite for [`ProjectRepo`].

use crate::AppError;
use crate::ports::{Clock, IdGen, ProjectRepo};
use crate::testing::suites::helpers::unwrap_ok;
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::test_support::abs_path;
use kas_domain::{
    IconColor, IsolationMode, Project, ProjectDescription, ProjectIcon, ProjectId, ProjectName,
};
use std::time::Duration;
use time::OffsetDateTime;

/// Runs the generic [`ProjectRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn ProjectRepo) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);

    let missing = ProjectId::from_uuid(ids.next_uuid());
    let got = repo.get(missing).await;
    assert!(matches!(got, Ok(None)));

    let deleted = repo.delete(missing).await;
    assert!(matches!(
        deleted,
        Err(AppError::NotFound {
            entity: "project",
            ..
        })
    ));

    let Some(name_a) = unwrap_ok(ProjectName::new("Alpha")) else {
        return;
    };
    let Some(name_b) = unwrap_ok(ProjectName::new("Beta")) else {
        return;
    };

    let id_later = ProjectId::from_uuid(ids.next_uuid());
    let id_earlier = ProjectId::from_uuid(ids.next_uuid());

    clock.advance(Duration::from_secs(10));
    let mut later = Project::new(id_later, name_b.clone(), clock.now());
    assert!(later.set_root(abs_path("later")).is_ok());
    clock.set(OffsetDateTime::UNIX_EPOCH);
    let mut earlier = Project::new(id_earlier, name_a, clock.now());
    assert!(earlier.set_root(abs_path("earlier")).is_ok());

    assert!(repo.save(&later).await.is_ok());
    assert!(repo.save(&earlier).await.is_ok());

    let listed = repo.list().await;
    assert!(listed.is_ok());
    if let Ok(projects) = listed {
        assert_eq!(projects.len(), 2);
        assert_eq!(projects[0].id(), id_earlier);
        assert_eq!(projects[1].id(), id_later);
    }

    let mut renamed = earlier.clone();
    renamed.rename(name_b);
    assert!(repo.save(&renamed).await.is_ok());
    let round_trip = repo.get(id_earlier).await;
    assert!(matches!(round_trip, Ok(Some(ref project)) if project.name().as_str() == "Beta"));

    assert!(repo.delete(id_earlier).await.is_ok());
    assert!(matches!(repo.get(id_earlier).await, Ok(None)));

    round_trip_identity_fields(repo, &ids, &clock).await;
}

async fn round_trip_identity_fields(
    repo: &dyn ProjectRepo,
    ids: &SequentialIdGen,
    clock: &FixedClock,
) {
    let Some(emoji) = unwrap_ok(ProjectIcon::emoji("🚀", IconColor::Blue)) else {
        return;
    };
    let cases: [(ProjectIcon, IsolationMode, Option<&str>); 3] = [
        (ProjectIcon::Monogram, IsolationMode::InPlace, None),
        (emoji, IsolationMode::Worktrees, Some("A short description")),
        (
            ProjectIcon::Image {
                file: "icon.png".into(),
            },
            IsolationMode::InPlace,
            Some("with image"),
        ),
    ];
    for (icon, isolation, description) in cases {
        let id = ProjectId::from_uuid(ids.next_uuid());
        let Some(name) = unwrap_ok(ProjectName::new("Identity")) else {
            return;
        };
        let identity_root = abs_path("identity");
        let mut project = Project::new(id, name, clock.now());
        assert!(project.set_root(identity_root.clone()).is_ok());
        project.set_icon(icon.clone());
        project.set_isolation(isolation);
        if let Some(text) = description {
            let Some(desc) = unwrap_ok(ProjectDescription::new(text)) else {
                return;
            };
            project.set_description(Some(desc));
        }
        assert!(repo.save(&project).await.is_ok());
        let Some(loaded) = unwrap_ok(repo.get(id).await) else {
            return;
        };
        assert!(loaded.is_some());
        let Some(loaded) = loaded else {
            return;
        };
        assert_eq!(loaded.icon(), &icon);
        assert_eq!(loaded.isolation(), isolation);
        assert!(loaded.coordinator_can_edit_identity());
        assert_eq!(
            loaded.description().map(ProjectDescription::as_str),
            description
        );
        assert_eq!(loaded.root(), identity_root.as_path());
        assert!(loaded.storage_path().is_none());
        assert!(repo.delete(id).await.is_ok());
    }

    let id = ProjectId::from_uuid(ids.next_uuid());
    let Some(name) = unwrap_ok(ProjectName::new("NoCoord")) else {
        return;
    };
    let mut project = Project::new(id, name, clock.now());
    assert!(project.set_root(abs_path("no-coord")).is_ok());
    project.set_coordinator_can_edit_identity(false);
    assert!(repo.save(&project).await.is_ok());
    let Some(loaded) = unwrap_ok(repo.get(id).await) else {
        return;
    };
    assert!(loaded.is_some());
    if let Some(loaded) = loaded {
        assert!(!loaded.coordinator_can_edit_identity());
    }

    let id = ProjectId::from_uuid(ids.next_uuid());
    let Some(name) = unwrap_ok(ProjectName::new("Storage")) else {
        return;
    };
    let mut project = Project::new(id, name, clock.now());
    assert!(project.set_root(abs_path("storage-root")).is_ok());
    let override_path = abs_path("storage-zone");
    assert!(
        project
            .set_storage_path(Some(override_path.clone()))
            .is_ok()
    );
    assert!(repo.save(&project).await.is_ok());
    let Some(loaded) = unwrap_ok(repo.get(id).await) else {
        return;
    };
    if let Some(loaded) = loaded {
        assert_eq!(loaded.storage_path(), Some(override_path.as_path()));
    }
}
