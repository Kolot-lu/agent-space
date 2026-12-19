//! Behaviour suite for [`SummaryRepo`].

use crate::ports::{ProjectRepo, SummaryRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{ModuleSummary, Project, ProjectId, ProjectName};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic summary-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn SummaryRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    save_project(projects, project).await;

    assert!(matches!(repo.get(project, "src").await, Ok(None)));

    let first = ModuleSummary {
        project,
        path: "src".into(),
        text: "first".into(),
        source_hash: "tree-a".into(),
        generated_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert!(repo.save(&first).await.is_ok());
    assert_eq!(repo.get(project, "src").await.ok().flatten(), Some(first));

    let second = ModuleSummary {
        project,
        path: "src".into(),
        text: "second".into(),
        source_hash: "tree-b".into(),
        generated_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert!(repo.save(&second).await.is_ok());
    assert_eq!(
        repo.get(project, "src")
            .await
            .ok()
            .flatten()
            .map(|summary| summary.text),
        Some("second".into())
    );
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId) {
    let Some(name) = unwrap_ok(ProjectName::new("Summaries")) else {
        return;
    };
    let mut project = Project::new(id, name, OffsetDateTime::UNIX_EPOCH);
    assert!(project.set_root(abs_path("summary-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}
