//! A second onboarding run keeps what exists and proposes only what is new.

use super::support::{Fx, agents_findings, fixture, numbered_titles, seed_findings};
use super::{agents_list, onboard_sheet, rule_counts, status_filter};
use kas_domain::{ChangeKind, Changeset, RecordStatus};

fn proposed_rules(sheet: &Changeset) -> usize {
    sheet
        .items()
        .iter()
        .filter(|item| matches!(item.kind(), ChangeKind::ProposeRule { .. }))
        .count()
}

fn seed_rules(fx: &Fx, agents: &str) {
    fx.files.set_content("AGENTS.md", agents.to_owned());
    seed_findings(fx, agents_findings(fx));
}

#[tokio::test]
async fn running_twice_keeps_the_same_proposal_count() {
    let fx = fixture().await;
    seed_rules(
        &fx,
        &agents_list(&["Keep tests green always", "Prefer small focused commits"]),
    );
    let first = onboard_sheet(&fx).await;
    assert_eq!(proposed_rules(&first), 2);
    assert_eq!(rule_counts(&fx).await, (2, 0));
    let second = onboard_sheet(&fx).await;
    assert_eq!(proposed_rules(&second), 0);
    assert_eq!(rule_counts(&fx).await, (2, 0));
    let last = fx.notes.recorded().last().cloned().expect("note");
    assert!(last.1.contains("0 rules proposed"));
    assert!(last.1.contains("2 rules already known, not proposed again"));
}

#[tokio::test]
async fn rerun_adds_only_the_new_rule_and_skips_rejected_ones() {
    let fx = fixture().await;
    seed_rules(
        &fx,
        &agents_list(&["Keep tests green always", "Prefer small focused commits"]),
    );
    onboard_sheet(&fx).await;
    let waiting = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("list");
    let rejected = waiting
        .iter()
        .find(|view| view.record.title().contains("small focused"))
        .expect("rule");
    fx.rules
        .reject(fx.project, rejected.record.id(), None)
        .await
        .expect("reject");
    fx.files.set_content(
        "AGENTS.md",
        agents_list(&[
            "**Keep** tests green, always!",
            "Prefer small focused commits",
            "Write docs for public APIs",
        ]),
    );
    let second = onboard_sheet(&fx).await;
    assert_eq!(proposed_rules(&second), 1);
    assert_eq!(rule_counts(&fx).await, (2, 0));
}

#[tokio::test]
async fn changed_text_updates_the_waiting_proposal_in_place() {
    let fx = fixture().await;
    seed_rules(
        &fx,
        "## Testing\n\n- Run the whole test suite before you push any change\n",
    );
    onboard_sheet(&fx).await;
    let before = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("list");
    assert_eq!(before.len(), 1);
    fx.files.set_content(
        "AGENTS.md",
        "## Testing\n\n- Run the whole test suite before you push any change\n  \
         Use the scoped runner while you work.\n"
            .to_owned(),
    );
    let second = onboard_sheet(&fx).await;
    assert_eq!(proposed_rules(&second), 0);
    let after = fx
        .rules
        .list(fx.project, status_filter(RecordStatus::Proposed))
        .await
        .expect("list");
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].record.id(), before[0].record.id());
    assert!(after[0].record.body().contains("scoped runner"));
    let last = fx.notes.recorded().last().cloned().expect("note");
    assert!(last.1.contains("1 waiting rule proposals updated"));
}

#[tokio::test]
async fn cap_counts_proposals_that_still_wait() {
    let fx = fixture().await;
    let titles = numbered_titles(90);
    let refs: Vec<&str> = titles.iter().map(String::as_str).collect();
    seed_rules(&fx, &agents_list(&refs));
    assert_eq!(proposed_rules(&onboard_sheet(&fx).await), 90);
    let more = numbered_titles(120);
    let refs: Vec<&str> = more.iter().map(String::as_str).collect();
    fx.files.set_content("AGENTS.md", agents_list(&refs));
    let second = onboard_sheet(&fx).await;
    assert_eq!(proposed_rules(&second), 10);
    let last = fx.notes.recorded().last().cloned().expect("note");
    assert!(
        last.1
            .contains("20 more rules not proposed: the review queue is full")
    );
}
