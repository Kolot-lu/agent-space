//! `conflicts` and `get` on the rule service.

use super::support::{activate, fx, input, propose};
use kas_domain::{RecordStatus, RuleIssueKind, RuleScope};

#[tokio::test]
async fn conflicts_finds_an_active_pair_and_ignores_proposed() {
    let fx = fx().await;
    activate(&fx, "Use squash merges", RuleScope::Project).await;
    activate(&fx, "Never use squash merges", RuleScope::Project).await;
    propose(&fx, "Never use squash merges please", RuleScope::Project).await;
    let pairs = fx.rules.conflicts(fx.project).await.expect("conflicts");
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert_eq!(pairs[0].kind, RuleIssueKind::Conflict);
    let titles = [pairs[0].a.record.title(), pairs[0].b.record.title()];
    assert!(titles.contains(&"Use squash merges"), "{titles:?}");
    assert!(titles.contains(&"Never use squash merges"), "{titles:?}");
}

#[tokio::test]
async fn get_returns_a_retired_rule() {
    let fx = fx().await;
    let added = fx
        .rules
        .add_by_user(
            fx.project,
            input("Retire me", "Retire me", RuleScope::Project),
        )
        .await
        .expect("add");
    fx.rules
        .retire(fx.project, added.record.id(), None)
        .await
        .expect("retire");
    let loaded = fx
        .rules
        .get(fx.project, added.record.id())
        .await
        .expect("get");
    assert_eq!(loaded.record.status(), RecordStatus::Retired);
    assert_eq!(loaded.record.title(), "Retire me");
}
