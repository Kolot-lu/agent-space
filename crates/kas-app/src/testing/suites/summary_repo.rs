//! Behaviour suite for [`SummaryRepo`].

use crate::ports::{ProjectRepo, SummaryRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{ModuleSummary, Project, ProjectId, ProjectName, RepoId};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic summary-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn SummaryRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    let repo_id = RepoId::from_uuid(Uuid::from_u128(42));
    let other = RepoId::from_uuid(Uuid::from_u128(43));
    save_project(projects, project).await;

    assert!(matches!(repo.get(project, repo_id, "src").await, Ok(None)));

    let first = ModuleSummary {
        project,
        repo: repo_id,
        path: "src".into(),
        text: "first".into(),
        source_hash: "tree-a".into(),
        generated_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert!(repo.save(&first).await.is_ok());
    assert_eq!(
        repo.get(project, repo_id, "src").await.ok().flatten(),
        Some(first)
    );

    let second = ModuleSummary {
        project,
        repo: repo_id,
        path: "src".into(),
        text: "second".into(),
        source_hash: "tree-b".into(),
        generated_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert!(repo.save(&second).await.is_ok());
    assert_eq!(
        summary_text(repo, project, repo_id, "src").await,
        Some("second".into())
    );

    let twin = ModuleSummary {
        project,
        repo: other,
        path: "src".into(),
        text: "other repo".into(),
        source_hash: "tree-c".into(),
        generated_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert!(repo.save(&twin).await.is_ok());
    assert_eq!(
        summary_text(repo, project, other, "src").await,
        Some("other repo".into())
    );
    assert_eq!(
        summary_text(repo, project, repo_id, "src").await,
        Some("second".into())
    );
}

async fn summary_text(
    repo: &dyn SummaryRepo,
    project: ProjectId,
    repo_id: RepoId,
    path: &str,
) -> Option<String> {
    repo.get(project, repo_id, path)
        .await
        .ok()
        .flatten()
        .map(|summary| summary.text)
}

async fn save_project(projects: &dyn ProjectRepo, id: ProjectId) {
    let Some(name) = unwrap_ok(ProjectName::new("Summaries")) else {
        return;
    };
    let mut project = Project::new(id, name, OffsetDateTime::UNIX_EPOCH);
    assert!(project.set_root(abs_path("summary-suite")).is_ok());
    assert!(projects.save(&project).await.is_ok());
}
