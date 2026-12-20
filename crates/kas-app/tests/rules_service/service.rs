//! Contract service checks on fakes.

use super::support::{
    activate, activate_matching_rules, fx, input, propose, search_titles, titles,
};
use kas_app::AppError;
use kas_domain::{RecordStatus, RoleName, RuleScope, RuleSource, RuleTarget};

#[tokio::test]
async fn sixth_open_proposal_is_refused() {
    let fx = fx().await;
    for index in 0..5 {
        propose(&fx, &format!("Rule {index}"), RuleScope::Project).await;
    }
    let err = fx
        .rules
        .propose(
            fx.project,
            super::support::agent_sender(fx.proposer),
            RuleSource::Agent,
            input("Rule 5", "Rule 5", RuleScope::Project),
        )
        .await
        .expect_err("cap");
    assert!(matches!(err, AppError::Validation(_)), "{err:?}");
}

#[tokio::test]
async fn approve_with_edit_stores_edited_text() {
    let fx = fx().await;
    let proposed = propose(&fx, "Old title", RuleScope::Project).await;
    let approved = fx
        .rules
        .approve(
            fx.project,
            proposed.record.id(),
            Some(input("Edited title", "Edited body", RuleScope::Project)),
        )
        .await
        .expect("approve");
    assert_eq!(approved.record.title(), "Edited title");
    assert_eq!(approved.record.body(), "Edited body");
    assert_eq!(approved.record.status(), RecordStatus::Active);
}

#[tokio::test]
async fn edit_of_active_rule_supersedes_and_copies_meta() {
    let fx = fx().await;
    let active = activate(&fx, "Original", RuleScope::Project).await;
    let edited = fx
        .rules
        .edit(
            fx.project,
            active.record.id(),
            input(
                "Successor",
                "Successor body",
                RuleScope::Role(RoleName::new("core").expect("role")),
            ),
        )
        .await
        .expect("edit");
    let old = fx
        .memory
        .record(fx.project, active.record.id())
        .await
        .expect("old");
    assert_eq!(old.status(), RecordStatus::Superseded);
    assert_eq!(edited.record.status(), RecordStatus::Active);
    assert_eq!(edited.record.supersedes(), Some(active.record.id()));
    assert_eq!(edited.meta.source(), active.meta.source());
    assert_eq!(edited.meta.proposed_by(), active.meta.proposed_by());
}

#[tokio::test]
async fn for_target_keeps_matching_active_rules_in_contract_order() {
    let fx = fx().await;
    let module = super::support::save_node(&fx, None, kas_domain::PlanNodeKind::Product, "P").await;
    activate_matching_rules(&fx, module.id()).await;
    propose(&fx, "Still proposed", RuleScope::Project).await;
    let retired = activate(&fx, "Retired rule", RuleScope::Project).await;
    fx.rules
        .retire(fx.project, retired.record.id(), None)
        .await
        .expect("retire");
    let target = RuleTarget {
        role: Some(RoleName::new("core").expect("role")),
        nodes: vec![module.id()],
        files: vec!["crates/x/src/a.rs".into()],
    };
    let matched = fx
        .rules
        .for_target(fx.project, &target)
        .await
        .expect("match");
    assert_eq!(
        titles(&matched),
        vec![
            "Glob rule".to_owned(),
            "Module rule".to_owned(),
            "Core rule".to_owned(),
            "Project rule".to_owned(),
        ]
    );
    let hits = search_titles(&fx, "rule").await;
    assert!(hits.iter().any(|title| title == "Project rule"), "{hits:?}");
    assert!(
        !hits.iter().any(|title| title == "Still proposed"),
        "{hits:?}"
    );
    assert!(
        !hits.iter().any(|title| title == "Retired rule"),
        "{hits:?}"
    );
}
