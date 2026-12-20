//! Behaviour suite for [`OnboardingRepo`].

use crate::ports::{ChangesetRepo, OnboardingRepo, ProjectRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::test_support::abs_path;
use kas_domain::{
    AutonomyPolicy, ChangeAuthor, ChangeKind, Changeset, ChangesetId, EnvFileFound, ProjectId,
    RepoFindings, RepoId,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic onboarding-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(
    projects: &dyn ProjectRepo,
    changesets: &dyn ChangesetRepo,
    repo: &dyn OnboardingRepo,
) {
    let project = ProjectId::from_uuid(Uuid::from_u128(71));
    save_suite_project(projects, project, "OnbAlpha", "onboarding-suite-a").await;
    let sheet = must_changeset(1, project);
    let Some(sheet) = sheet else {
        return;
    };
    assert!(changesets.save(&sheet).await.is_ok());

    let missing = ChangesetId::from_uuid(Uuid::from_u128(90));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);

    let first = sample_findings("API_TOKEN", 1);
    assert!(repo.save(sheet.id(), project, &first).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get(sheet.id()).await).flatten(),
        Some(first.clone())
    );

    let second = sample_findings("OTHER_KEY", 2);
    assert!(repo.save(sheet.id(), project, &second).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get(sheet.id()).await).flatten(),
        Some(second)
    );
}

/// Project delete removes stored findings.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run_project_delete(
    projects: &dyn ProjectRepo,
    changesets: &dyn ChangesetRepo,
    repo: &dyn OnboardingRepo,
) {
    let project = ProjectId::from_uuid(Uuid::from_u128(72));
    save_suite_project(projects, project, "OnbDel", "onboarding-suite-del").await;
    let Some(sheet) = must_changeset(2, project) else {
        return;
    };
    assert!(changesets.save(&sheet).await.is_ok());
    assert!(
        repo.save(sheet.id(), project, &sample_findings("KEEP", 3))
            .await
            .is_ok()
    );
    assert!(projects.delete_data(project).await.is_ok());
    assert_eq!(unwrap_ok(repo.get(sheet.id()).await).flatten(), None);
}

fn must_changeset(n: u128, project: ProjectId) -> Option<Changeset> {
    unwrap_ok(Changeset::new(
        ChangesetId::from_uuid(Uuid::from_u128(80 + n)),
        project,
        ChangeAuthor::User,
        "onboard".into(),
        vec![ChangeKind::StartIndexing],
        &AutonomyPolicy::new_default(),
        OffsetDateTime::UNIX_EPOCH,
    ))
}

fn sample_findings(key: &str, n: u128) -> Vec<(RepoId, RepoFindings)> {
    vec![(
        RepoId::from_uuid(Uuid::from_u128(100 + n)),
        RepoFindings {
            root: abs_path(format!("onboarding-suite-{n}")),
            git: None,
            stack: Vec::new(),
            rule_files: Vec::new(),
            env_files: vec![EnvFileFound {
                path: ".env".into(),
                env: "default".into(),
                example: false,
                keys: vec![key.to_owned()],
                skipped_lines: 0,
            }],
            mcp_configs: Vec::new(),
            skills: Vec::new(),
            plan_files: Vec::new(),
            commands: Vec::new(),
            truncated: false,
        },
    )]
}

#[cfg(test)]
mod fake_suite {
    use super::{run, run_project_delete};
    use crate::ports::OnboardingRepo;
    use crate::testing::InMemoryEventLog;
    use crate::testing::repos::{
        FakeChangesetRepo, FakeOnboardingRepo, InMemoryAgentRepo, InMemoryMessageRepo,
        InMemoryPermissionRepo, InMemoryProjectDataLinks, InMemoryProjectRepo, InMemoryTaskRepo,
    };
    use std::sync::Arc;

    fn wired() -> (
        InMemoryProjectRepo,
        FakeChangesetRepo,
        Arc<FakeOnboardingRepo>,
    ) {
        let projects = InMemoryProjectRepo::new();
        let onboarding = Arc::new(FakeOnboardingRepo::new());
        projects.attach_data(InMemoryProjectDataLinks {
            agents: Arc::new(InMemoryAgentRepo::new()),
            tasks: Arc::new(InMemoryTaskRepo::new()),
            messages: Arc::new(InMemoryMessageRepo::new()),
            permissions: Arc::new(InMemoryPermissionRepo::new()),
            event_log: Arc::new(InMemoryEventLog::new()),
            onboarding: Arc::clone(&onboarding),
        });
        (projects, FakeChangesetRepo::new(), onboarding)
    }

    #[tokio::test]
    async fn fake_onboarding_repo_suite() {
        let (projects, changesets, onboarding) = wired();
        run(&projects, &changesets, onboarding.as_ref()).await;
    }

    #[tokio::test]
    async fn fake_project_delete_removes_findings() {
        let (projects, changesets, onboarding) = wired();
        run_project_delete(&projects, &changesets, onboarding.as_ref()).await;
    }

    #[tokio::test]
    async fn fake_changeset_delete_removes_findings() {
        let (projects, changesets, onboarding) = wired();
        run(&projects, &changesets, onboarding.as_ref()).await;
        let id = kas_domain::ChangesetId::from_uuid(uuid::Uuid::from_u128(81));
        onboarding.delete_by_changeset(id);
        let loaded = OnboardingRepo::get(onboarding.as_ref(), id)
            .await
            .ok()
            .flatten();
        assert_eq!(loaded, None);
    }
}
