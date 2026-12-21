//! Rule import, preview, hygiene and glob matching across two repos.

use super::support::{activate, fx, glob, tracked_file};
use kas_domain::test_support::abs_path;
use kas_domain::{Repo, RepoId, RepoName, RuleTarget, StaleReason};

const AGENTS: &str = "- Always run clippy before opening a review.\n";

#[tokio::test]
async fn glob_named_for_backend_applies_only_there_and_plain_glob_matches_both() {
    let fx = two_repo_fx().await;
    activate(&fx, "Backend only", glob("backend:src/**")).await;
    activate(&fx, "Every repo", glob("src/**")).await;
    let backend = matching(&fx, "backend:src/lib.rs").await;
    let frontend = matching(&fx, "frontend:src/app.ts").await;
    assert!(backend.iter().any(|title| title == "Backend only"));
    assert!(backend.iter().any(|title| title == "Every repo"));
    assert!(!frontend.iter().any(|title| title == "Backend only"));
    assert!(frontend.iter().any(|title| title == "Every repo"));
}

#[tokio::test]
async fn import_preview_and_hygiene_see_a_rule_file_in_the_second_repo() {
    let fx = fx().await;
    push_repo(&fx, "frontend", "rules-second-root").await;
    fx.files.set_tracked(vec![tracked_file("AGENTS.md")]);
    fx.files.set_content("AGENTS.md", AGENTS);
    let listed = fx.rules.import_sources(fx.project).await.expect("sources");
    assert!(
        listed.iter().any(|row| row.path == "frontend:AGENTS.md"),
        "{listed:?}"
    );
    let preview = fx
        .rules
        .preview_import(fx.project, "frontend:AGENTS.md")
        .await
        .expect("preview");
    assert!(!preview.items.is_empty(), "{preview:?}");
    activate(&fx, "Front glob", glob("frontend:src/**")).await;
    let dead = fx.rules.stale(fx.project).await.expect("stale");
    assert!(
        dead.iter().any(|rule| rule.reasons.iter().any(
            |reason| matches!(reason, StaleReason::DeadGlob(pattern) if pattern == "frontend:src/**")
        )),
        "{dead:?}"
    );
    fx.files
        .set_tracked(vec![tracked_file("AGENTS.md"), tracked_file("src/app.ts")]);
    let live = fx.rules.stale(fx.project).await.expect("live");
    assert!(
        live.iter().all(|rule| rule.reasons.iter().all(
            |reason| !matches!(reason, StaleReason::DeadGlob(pattern) if pattern == "frontend:src/**")
        )),
        "{live:?}"
    );
}

#[tokio::test]
async fn one_repo_import_sources_keep_plain_paths() {
    let fx = fx().await;
    fx.files.set_tracked(vec![tracked_file("AGENTS.md")]);
    fx.files.set_content("AGENTS.md", AGENTS);
    let paths: Vec<String> = fx
        .rules
        .import_sources(fx.project)
        .await
        .expect("sources")
        .into_iter()
        .map(|row| row.path)
        .collect();
    assert_eq!(paths, vec!["AGENTS.md".to_owned()]);
}

async fn matching(fx: &super::support::Fx, file: &str) -> Vec<String> {
    fx.rules
        .for_target(
            fx.project,
            &RuleTarget {
                role: None,
                nodes: Vec::new(),
                files: vec![file.to_owned()],
            },
        )
        .await
        .expect("target")
        .into_iter()
        .map(|view| view.record.title().to_owned())
        .collect()
}

async fn two_repo_fx() -> super::support::Fx {
    let fx = fx().await;
    push_repo(&fx, "frontend", "rules-front").await;
    label_primary(&fx, "backend").await;
    fx
}

async fn push_repo(fx: &super::support::Fx, name: &str, folder: &str) {
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let added = Repo::new(
        RepoId::from_uuid(fx.deps.ids.next_uuid()),
        project.id(),
        RepoName::new(name).unwrap(),
        abs_path(folder),
        "main".into(),
        None,
        Vec::new(),
    )
    .unwrap();
    let mut list = project.repos().to_vec();
    list.push(added);
    project.set_repos(list).unwrap();
    fx.deps.projects.save(&project).await.unwrap();
}

async fn label_primary(fx: &super::support::Fx, name: &str) {
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let head = &project.repos()[0];
    let labeled = Repo::new(
        head.id(),
        project.id(),
        RepoName::new(name).unwrap(),
        head.path().to_path_buf(),
        head.default_branch().into(),
        None,
        Vec::new(),
    )
    .unwrap();
    let mut list = project.repos().to_vec();
    list[0] = labeled;
    project.set_repos(list).unwrap();
    fx.deps.projects.save(&project).await.unwrap();
}
