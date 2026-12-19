//! Behaviour suite for [`StorageMarks`].

use crate::ports::{ProjectRepo, StorageMarks};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{AgentId, Project, ProjectId, ProjectName};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic storage-marks checks against `marks`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, marks: &dyn StorageMarks) {
    let project = ProjectId::from_uuid(Uuid::from_u128(11));
    let Some(name) = unwrap_ok(ProjectName::new("Marks")) else {
        return;
    };
    let mut entity = Project::new(project, name, OffsetDateTime::UNIX_EPOCH);
    assert!(entity.set_root(abs_path("marks-project")).is_ok());
    assert!(projects.save(&entity).await.is_ok());
    assert!(matches!(unwrap_ok(marks.get_all(project).await), Some(list) if list.is_empty()));

    let first = OffsetDateTime::UNIX_EPOCH;
    let later = first + time::Duration::hours(2);
    assert!(
        marks
            .set_auto_since(project, "worktrees/a/repo", first)
            .await
            .is_ok()
    );
    assert!(
        marks
            .set_auto_since(project, "worktrees/a/repo", later)
            .await
            .is_ok()
    );
    let stored = unwrap_ok(marks.get_all(project).await).unwrap_or_default();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].auto_since, Some(first));

    assert!(
        marks
            .clear_auto_since(project, "worktrees/a/repo")
            .await
            .is_ok()
    );
    let cleared = unwrap_ok(marks.get_all(project).await).unwrap_or_default();
    assert_eq!(cleared[0].auto_since, None);

    let agent = AgentId::from_uuid(Uuid::from_u128(22));
    assert!(
        marks
            .request_approval(project, "tmp/worker", agent)
            .await
            .is_ok()
    );
    let approved = unwrap_ok(marks.get_all(project).await).unwrap_or_default();
    let tmp = approved.iter().find(|mark| mark.rel_path == "tmp/worker");
    assert_eq!(tmp.and_then(|mark| mark.approval_requested_by), Some(agent));

    assert!(marks.clear_approval(project, "tmp/worker").await.is_ok());
    let dismissed = unwrap_ok(marks.get_all(project).await).unwrap_or_default();
    let tmp = dismissed.iter().find(|mark| mark.rel_path == "tmp/worker");
    assert_eq!(tmp.and_then(|mark| mark.approval_requested_by), None);
    assert!(marks.clear_approval(project, "missing/path").await.is_ok());

    assert!(marks.remove(project, "worktrees/a/repo").await.is_ok());
    assert!(marks.remove(project, "tmp/worker").await.is_ok());
    assert!(matches!(unwrap_ok(marks.get_all(project).await), Some(list) if list.is_empty()));
}
