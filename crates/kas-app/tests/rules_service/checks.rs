//! Setting rule checks and reporting dead check files.

use super::support::{activate, fx, propose, rules_changed, tracked_file};
use kas_app::{AppError, RuleInput};
use kas_domain::test_support::abs_path;
use kas_domain::{
    CheckKind, Project, ProjectId, ProjectName, RecordStatus, RuleCheck, RuleScope, StaleReason,
};
use time::OffsetDateTime;

fn daemon(id: &str) -> RuleCheck {
    RuleCheck {
        kind: CheckKind::Daemon,
        reference: id.into(),
    }
}

fn lint(path: &str) -> RuleCheck {
    RuleCheck {
        kind: CheckKind::LintConfig,
        reference: path.into(),
    }
}

fn hook_name() -> RuleCheck {
    RuleCheck {
        kind: CheckKind::GitHook,
        reference: "pre-commit".into(),
    }
}

fn hook_path(path: &str) -> RuleCheck {
    RuleCheck {
        kind: CheckKind::GitHook,
        reference: path.into(),
    }
}

#[tokio::test]
async fn set_checks_on_active_and_proposed_rules() {
    let fx = fx().await;
    fx.files.set_tracked(vec![tracked_file("clippy.toml")]);
    let active = activate(&fx, "Active checks", RuleScope::Project).await;
    let proposed = propose(&fx, "Proposed checks", RuleScope::Project).await;
    let before = rules_changed(&fx);
    let updated = fx
        .rules
        .set_checks(
            fx.project,
            active.record.id(),
            vec![daemon("tests_pass"), lint("clippy.toml")],
        )
        .await
        .expect("active");
    assert_eq!(updated.meta.enforced_by().len(), 2);
    fx.rules
        .set_checks(fx.project, proposed.record.id(), vec![hook_name()])
        .await
        .expect("proposed");
    assert_eq!(rules_changed(&fx), before + 2);
}

#[tokio::test]
async fn set_checks_rejects_retired_superseded_and_other_project() {
    let fx = fx().await;
    let retired = activate(&fx, "Retire checks", RuleScope::Project).await;
    fx.rules
        .retire(fx.project, retired.record.id(), None)
        .await
        .expect("retire");
    let retired_err = fx
        .rules
        .set_checks(fx.project, retired.record.id(), vec![daemon("tests_pass")])
        .await
        .expect_err("retired");
    assert!(
        matches!(retired_err, AppError::Validation(_)),
        "{retired_err:?}"
    );

    let original = activate(&fx, "Edit checks", RuleScope::Project).await;
    fx.rules
        .edit(
            fx.project,
            original.record.id(),
            RuleInput {
                title: "Edited checks".into(),
                body: "Edited checks".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("edit");
    let superseded = fx
        .rules
        .set_checks(fx.project, original.record.id(), vec![daemon("tests_pass")])
        .await
        .expect_err("superseded");
    assert!(
        matches!(superseded, AppError::Validation(_)),
        "{superseded:?}"
    );
    assert_eq!(
        fx.rules
            .get(fx.project, original.record.id())
            .await
            .expect("old")
            .record
            .status(),
        RecordStatus::Superseded
    );

    let other = save_other_project(&fx).await;
    let foreign = fx
        .rules
        .set_checks(other, retired.record.id(), vec![daemon("tests_pass")])
        .await
        .expect_err("other project");
    assert!(
        matches!(foreign, AppError::NotFound { entity: "rule", .. }),
        "{foreign:?}"
    );
}

#[tokio::test]
async fn set_checks_requires_tracked_files_and_dedupes() {
    let fx = fx().await;
    fx.files.set_tracked(vec![
        tracked_file("clippy.toml"),
        tracked_file(".githooks/pre-commit"),
    ]);
    let rule = activate(&fx, "Tracked checks", RuleScope::Project).await;
    let missing = fx
        .rules
        .set_checks(fx.project, rule.record.id(), vec![lint("missing.toml")])
        .await
        .expect_err("untracked");
    assert_eq!(
        missing.to_string(),
        "no tracked file missing.toml",
        "{missing:?}"
    );
    let stored = fx
        .rules
        .set_checks(
            fx.project,
            rule.record.id(),
            vec![
                daemon("tests_pass"),
                daemon("tests_pass"),
                lint("clippy.toml"),
                hook_path(".githooks/pre-commit"),
            ],
        )
        .await
        .expect("dedupe");
    assert_eq!(stored.meta.enforced_by().len(), 3);
}

#[tokio::test]
async fn set_checks_without_a_repo_allows_daemon_and_hook_names() {
    let fx = fx().await;
    let project = save_bare_project(&fx).await;
    let rule = fx
        .rules
        .add_by_user(
            project,
            RuleInput {
                title: "No repo".into(),
                body: "No repo".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("add");
    let rejected = fx
        .rules
        .set_checks(project, rule.record.id(), vec![lint("clippy.toml")])
        .await
        .expect_err("file kind");
    assert_eq!(rejected.to_string(), "no tracked file clippy.toml");
    fx.rules
        .set_checks(
            project,
            rule.record.id(),
            vec![daemon("owned_paths_only"), hook_name()],
        )
        .await
        .expect("daemon and hook name");
}

#[tokio::test]
async fn stale_reports_dead_check_after_the_file_leaves_the_tracked_list() {
    let fx = fx().await;
    fx.files.set_tracked(vec![tracked_file("clippy.toml")]);
    let active = activate(&fx, "Lint rule", RuleScope::Project).await;
    fx.rules
        .set_checks(fx.project, active.record.id(), vec![lint("clippy.toml")])
        .await
        .expect("set");
    let proposed = propose(&fx, "Proposed lint", RuleScope::Project).await;
    fx.rules
        .set_checks(fx.project, proposed.record.id(), vec![lint("clippy.toml")])
        .await
        .expect("proposed set");
    fx.files.set_tracked(vec![tracked_file("src/lib.rs")]);
    let stale = fx.rules.stale(fx.project).await.expect("stale");
    let row = stale
        .iter()
        .find(|rule| rule.id == active.record.id())
        .expect("active stale");
    assert!(
        row.reasons
            .iter()
            .any(|reason| matches!(reason, StaleReason::DeadCheck(reference) if reference == "clippy.toml")),
        "{row:?}"
    );
    assert!(
        stale.iter().all(|rule| rule.id != proposed.record.id()),
        "{stale:?}"
    );
}

async fn save_other_project(fx: &super::support::Fx) -> ProjectId {
    save_project(fx, "Other", true).await
}

async fn save_bare_project(fx: &super::support::Fx) -> ProjectId {
    save_project(fx, "Bare", false).await
}

async fn save_project(fx: &super::support::Fx, name: &str, with_repo: bool) -> ProjectId {
    let id = ProjectId::from_uuid(fx.deps.ids.next_uuid());
    let mut project = Project::new(
        id,
        ProjectName::new(name).expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    let root = abs_path(format!("rules-checks-{name}"));
    project.set_root(root.clone()).expect("root");
    if with_repo {
        let repo = kas_domain::Repo::new(
            kas_domain::RepoId::from_uuid(fx.deps.ids.next_uuid()),
            id,
            kas_domain::RepoName::new("main").expect("repo"),
            root,
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo");
        project.set_repos(vec![repo]).expect("repos");
    }
    fx.deps.projects.save(&project).await.expect("project");
    id
}
