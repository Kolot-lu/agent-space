//! System-authored changesets bypass the per-proposer rule cap.

use super::support::{agent_author, fixture, propose};
use kas_domain::{ChangeAuthor, ChangeKind, ItemStatus, RuleInput, RuleScope};

fn six_rules() -> Vec<ChangeKind> {
    (0..6)
        .map(|n| ChangeKind::ProposeRule {
            input: RuleInput {
                title: format!("Keep tests green always {n}"),
                body: format!("Rule body number {n} stays unique."),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        })
        .collect()
}

#[tokio::test]
async fn system_applies_six_rule_proposals() {
    let fx = fixture().await;
    let sheet = propose(&fx, ChangeAuthor::System, "system rules", six_rules()).await;
    assert_eq!(sheet.author(), &ChangeAuthor::System);
    assert!(
        sheet
            .items()
            .iter()
            .all(|item| matches!(item.status(), ItemStatus::Applied))
    );
    assert_eq!(sheet.items().len(), 6);
}

#[tokio::test]
async fn agent_sixth_rule_hits_the_proposer_cap() {
    let fx = fixture().await;
    let sheet = propose(&fx, agent_author(&fx), "agent rules", six_rules()).await;
    let applied = sheet
        .items()
        .iter()
        .filter(|item| matches!(item.status(), ItemStatus::Applied))
        .count();
    assert_eq!(applied, 5);
    match sheet.items()[5].status() {
        ItemStatus::Failed { error } => {
            assert!(
                error.contains("at most 5 open rule proposals per proposer"),
                "{error}"
            );
        }
        other => {
            assert!(
                matches!(other, ItemStatus::Failed { .. }),
                "expected cap failure, got {other:?}"
            );
        }
    }
}
