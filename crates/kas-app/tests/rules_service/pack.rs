//! Rules section of the context pack.

use super::support::{activate, activate_matching_rules, fx, propose, save_node, task_with};
use kas_app::ProjectScope;
use kas_domain::{PackSectionKind, PlanNodeKind, RuleScope};

#[tokio::test]
async fn pack_lists_matching_rules_in_contract_order_and_respects_budget() {
    let fx = fx().await;
    let product = save_node(&fx, None, PlanNodeKind::Product, "Product").await;
    let module = save_node(&fx, Some(product.id()), PlanNodeKind::Module, "M").await;
    let feature = save_node(&fx, Some(module.id()), PlanNodeKind::Feature, "F").await;
    activate_matching_rules(&fx, module.id()).await;
    propose(&fx, "Proposed rule", RuleScope::Project).await;
    let task = task_with(&fx, vec![feature.id()], &["crates/x/src/a.rs"]).await;
    let pack = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    let rules = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Rules)
        .expect("rules");
    let texts: Vec<&str> = rules.items.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(
        texts,
        vec![
            "- Glob rule (glob:crates/**)",
            &format!("- Module rule (module:{})", module.id()),
            "- Core rule (role:core)",
            "- Project rule",
        ]
    );
    assert!(!texts.iter().any(|text| text.contains("Ui rule")));
    assert!(!texts.iter().any(|text| text.contains("Proposed rule")));

    for index in 0..30 {
        let title = format!("{index:0>120}");
        activate(&fx, &title, RuleScope::Project).await;
    }
    let tight = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("budget");
    let rules = tight
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Rules)
        .expect("rules");
    assert!(rules.dropped > 0, "dropped={}", rules.dropped);
    assert!(tight.tokens <= tight.budget);
}
