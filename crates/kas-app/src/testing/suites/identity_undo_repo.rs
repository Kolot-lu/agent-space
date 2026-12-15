//! Behaviour suite for [`ProjectIdentityUndoRepo`].

use crate::ports::{Clock, IdGen, ProjectIdentityUndoRepo, ProjectRepo};
use crate::testing::suites::helpers::unwrap_ok;
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::test_support::abs_path;
use kas_domain::{
    IconColor, Project, ProjectDescription, ProjectIcon, ProjectId, ProjectIdentity, ProjectName,
};
use time::OffsetDateTime;

/// Runs the generic undo-repo checks against `repo`.
///
/// Creates a parent project in `projects` first so foreign keys succeed on SQLite.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn ProjectIdentityUndoRepo) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);
    let project = ProjectId::from_uuid(ids.next_uuid());
    let Some(name) = unwrap_ok(ProjectName::new("Alpha")) else {
        return;
    };
    let mut parent = Project::new(project, name.clone(), clock.now());
    assert!(parent.set_root(abs_path("undo")).is_ok());
    assert!(projects.save(&parent).await.is_ok());

    assert!(matches!(unwrap_ok(repo.take(project).await), Some(None)));

    let Some(desc) = unwrap_ok(ProjectDescription::new("before")) else {
        return;
    };
    let Some(icon) = unwrap_ok(ProjectIcon::emoji("🚀", IconColor::Blue)) else {
        return;
    };
    let previous = ProjectIdentity {
        name: name.clone(),
        description: Some(desc),
        icon: icon.clone(),
    };
    assert!(repo.save(project, &previous).await.is_ok());

    let Some(name2) = unwrap_ok(ProjectName::new("Beta")) else {
        return;
    };
    let replaced = ProjectIdentity {
        name: name2,
        description: None,
        icon: ProjectIcon::Monogram,
    };
    assert!(repo.save(project, &replaced).await.is_ok());

    let taken = unwrap_ok(repo.take(project).await);
    assert!(matches!(
        taken,
        Some(Some(ref identity)) if identity.name.as_str() == "Beta"
    ));
    assert!(matches!(unwrap_ok(repo.take(project).await), Some(None)));

    assert!(repo.save(project, &previous).await.is_ok());
    assert!(repo.clear(project).await.is_ok());
    assert!(matches!(unwrap_ok(repo.take(project).await), Some(None)));
    assert!(repo.clear(project).await.is_ok());
}
