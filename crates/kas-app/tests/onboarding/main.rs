//! `OnboardingService` builds one System changeset from two fixture repos.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod env_large;
mod env_nested;
mod env_set;
mod extras;
mod files;
mod icon_pick;
mod many_repos;
mod rerun;
mod sections;
mod support;

use kas_app::{AppError, RuleFilter};
use kas_domain::{ChangeAuthor, ChangeKind, Changeset, ItemStatus, RecordStatus};
use std::fmt::Write as _;
use support::{
    Fx, SECRET, agents_findings, empty_findings, env_file, fixture, numbered_titles, rule_file,
};

/// One `## <title>` section per title, its body repeating the title as a list item.
fn rule_sections(titles: &[&str]) -> String {
    let mut text = String::new();
    for title in titles {
        let _ = writeln!(text, "## {title}\n\n- {title}\n");
    }
    text
}

/// `AGENTS.md` in the main repo and `CLAUDE.md` in the second repo.
fn seed_rule_files(fx: &Fx, agents: String, claude: String) {
    fx.files.set_content("AGENTS.md", agents);
    fx.files.set_content("CLAUDE.md", claude);
    let mut second = empty_findings(&fx.path_b);
    second.rule_files = vec![rule_file("CLAUDE.md")];
    fx.detector.insert(fx.path_a.clone(), agents_findings(fx));
    fx.detector.insert(fx.path_b.clone(), second);
}

fn seed_two_repos(fx: &Fx) {
    fx.files.set_content(
        "AGENTS.md",
        rule_sections(&["Keep tests green always", "Prefer small focused commits"]),
    );
    fx.files.set_content(
        "CLAUDE.md",
        rule_sections(&["Keep tests green always", "Write docs for public APIs"]),
    );
    fx.env_files
        .put(&fx.path_a, ".env", &format!("API_TOKEN={SECRET}\n"), false);
    let mut first = empty_findings(&fx.path_a);
    first.rule_files = vec![rule_file("AGENTS.md")];
    first.env_files = vec![
        env_file(".env", "default", false, &["API_TOKEN", "bad-key"]),
        env_file(".env.example", "default", true, &["SKIP_ME"]),
    ];
    let mut second = empty_findings(&fx.path_b);
    second.rule_files = vec![rule_file("CLAUDE.md")];
    fx.detector.insert(fx.path_a.clone(), first);
    fx.detector.insert(fx.path_b.clone(), second);
}

fn status_filter(status: RecordStatus) -> RuleFilter {
    RuleFilter {
        statuses: vec![status],
        tag: None,
        scope: None,
    }
}

async fn rule_counts(fx: &Fx) -> (usize, usize) {
    let proposed = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("proposed");
    let active = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Active))
        .await
        .expect("active");
    (proposed.len(), active.len())
}

/// Bulk-imported proposals post one note that opens Rules → Proposed, never a Question each.
async fn assert_one_rules_note(fx: &Fx) {
    let messages = fx
        .deps
        .messages
        .list_by_project(fx.project, 100)
        .await
        .expect("messages");
    let rule_messages: Vec<_> = messages
        .iter()
        .filter(|message| message.subject().starts_with("Rule proposal"))
        .collect();
    assert_eq!(rule_messages.len(), 1, "{rule_messages:?}");
    assert_eq!(
        rule_messages[0].target(),
        Some(kas_domain::MessageTarget::RuleProposals)
    );
    assert!(
        rule_messages[0]
            .body()
            .starts_with("3 imported rule proposals")
    );
}

fn assert_import_pending(sheet: &Changeset) {
    let imports: Vec<_> = sheet
        .items()
        .iter()
        .filter(|item| matches!(item.kind(), ChangeKind::ImportSecrets { .. }))
        .collect();
    assert_eq!(imports.len(), 1);
    assert!(matches!(imports[0].status(), ItemStatus::Pending));
    match imports[0].kind() {
        ChangeKind::ImportSecrets { items, .. } => {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].name.as_str(), "API_TOKEN");
        }
        other => assert!(
            matches!(other, ChangeKind::ImportSecrets { .. }),
            "expected import, got {other:?}"
        ),
    }
}

#[tokio::test]
async fn onboard_two_repos_builds_one_changeset() {
    let fx = fixture().await;
    seed_two_repos(&fx);
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("onboard");
    let sheet = fx
        .changesets
        .get(fx.project, run.id)
        .await
        .expect("changeset");
    assert_eq!(sheet.author(), &ChangeAuthor::System);
    assert!(sheet.reason().contains("onboarding started by user"));
    assert_eq!(
        fx.changesets
            .list(fx.project, false, 10)
            .await
            .expect("list")
            .len(),
        1
    );
    assert!(matches!(sheet.items()[0].kind(), ChangeKind::StartIndexing));
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));
    assert_eq!(rule_counts(&fx).await, (3, 0));
    assert_one_rules_note(&fx).await;
    assert_import_pending(&sheet);
    let stored = fx
        .service
        .findings(fx.project, run.id)
        .await
        .expect("findings");
    assert_eq!(stored, run.findings);
    assert_eq!(stored.len(), 2);
    let notes = fx.notes.recorded();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].0, fx.agent);
    assert!(notes[0].1.contains(&format!("onboarding {}", run.id)));
    assert!(notes[0].1.contains("2 repos (0 skipped)"));
    assert!(notes[0].1.contains("3 rules proposed"));
    assert!(notes[0].1.contains("1 secret files waiting"));
    assert!(notes[0].1.contains("1 invalid secret keys dropped"));
    assert!(notes[0].1.contains("## Onboarding an existing project"));
    assert!(
        notes[0]
            .1
            .contains(&format!("get_onboarding_findings({})", run.id))
    );
    assert!(!notes[0].1.contains("<id>"));
    let sheet_json = serde_json::to_string(&sheet).expect("sheet json");
    let findings_json = serde_json::to_string(&stored).expect("findings json");
    assert!(!sheet_json.contains(SECRET));
    assert!(!findings_json.contains(SECRET));
}

#[tokio::test]
async fn one_run_proposes_at_most_one_hundred_fifty_rules() {
    let fx = fixture().await;
    let first = numbered_titles(0..160);
    let second = numbered_titles(1000..1160);
    seed_rule_files(&fx, titles_text(&first), titles_text(&second));
    let sheet = onboard_sheet(&fx).await;
    let rules = sheet
        .items()
        .iter()
        .filter(|item| matches!(item.kind(), ChangeKind::ProposeRule { .. }))
        .count();
    assert_eq!(rules, 150);
    let last = fx.notes.recorded().last().cloned().expect("note");
    assert!(
        last.1
            .contains("170 more rule sections not proposed (at most 150 per run and 300 waiting)"),
        "{}",
        last.1
    );
}

fn titles_text(titles: &[String]) -> String {
    let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
    rule_sections(&refs)
}

async fn onboard_sheet(fx: &Fx) -> Changeset {
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("onboard");
    fx.changesets
        .get(fx.project, run.id)
        .await
        .expect("changeset")
}

#[tokio::test]
async fn failed_repo_is_skipped_and_named() {
    let fx = fixture().await;
    fx.detector
        .insert(fx.path_a.clone(), empty_findings(&fx.path_a));
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("onboard");
    assert_eq!(run.findings.len(), 1);
    let notes = fx.notes.recorded();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].1.contains("1 repos (1 skipped)"));
    assert!(notes[0].1.contains("libs"));
}

#[tokio::test]
async fn all_failed_repos_error() {
    let fx = fixture().await;
    let err = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect_err("all failed");
    assert!(matches!(err, AppError::Runtime(_)));
    assert_eq!(
        fx.changesets
            .list(fx.project, false, 10)
            .await
            .expect("list"),
        [] as [Changeset; 0]
    );
}

#[tokio::test]
async fn findings_of_another_project_are_not_found() {
    let fx = fixture().await;
    fx.detector
        .insert(fx.path_a.clone(), empty_findings(&fx.path_a));
    fx.detector
        .insert(fx.path_b.clone(), empty_findings(&fx.path_b));
    let sheet = onboard_sheet(&fx).await;
    let err = fx
        .service
        .findings(fx.other, sheet.id())
        .await
        .expect_err("foreign");
    assert!(matches!(err, AppError::NotFound { .. }));
}
