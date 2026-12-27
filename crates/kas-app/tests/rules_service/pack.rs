//! Rules section of the context pack.

use super::support::{
    Fx, activate, activate_matching_rules, agent_sender, fx, propose, save_node, task_with,
};
use kas_app::{ProjectScope, RuleInput};
use kas_domain::{PackSectionKind, PlanNodeKind, RoleName, RuleScope, RuleSource};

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

async fn activate_text(fx: &Fx, title: &str, body: &str, scope: RuleScope, tags: &[&str]) {
    let input = RuleInput {
        title: title.into(),
        body: body.into(),
        scope,
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        reason: None,
    };
    let sender = agent_sender(fx.proposer);
    let proposed = fx
        .rules
        .propose(fx.project, sender, RuleSource::Agent, input)
        .await
        .expect("propose");
    fx.rules
        .approve(fx.project, proposed.record.id(), None)
        .await
        .expect("approve");
}

async fn section_texts(fx: &Fx, budget: Option<u32>, kind: PackSectionKind) -> Vec<String> {
    let task = task_with(fx, Vec::new(), &["crates/x/src/a.rs"]).await;
    let pack = fx
        .context
        .build(ProjectScope::Owner, task.id(), budget)
        .await
        .expect("pack");
    pack.sections
        .into_iter()
        .filter(|section| section.kind == kind)
        .flat_map(|section| section.items)
        .map(|item| item.text)
        .collect()
}

#[tokio::test]
async fn safety_rules_lead_the_task_section_with_their_text() {
    let fx = fx().await;
    activate_text(
        &fx,
        "Test flags",
        "Run tests with --all-features.",
        RuleScope::Project,
        &["Safety"],
    )
    .await;
    activate_text(
        &fx,
        "Hard rules",
        "1. Never read the live data folder.\n\n2. No real providers in tests.\n\nSource: AGENTS.md § Hard rules",
        RuleScope::Project,
        &[],
    )
    .await;
    activate_text(
        &fx,
        "Ui only",
        "Never start the app.",
        RuleScope::Role(RoleName::new("ui").expect("role")),
        &["safety"],
    )
    .await;
    activate(&fx, "Project rule", RuleScope::Project).await;

    let task = section_texts(&fx, None, PackSectionKind::Task).await;
    assert!(task[0].starts_with("Never read, cat, grep"), "{task:?}");
    assert!(
        task[1].starts_with("Safety rules of this project"),
        "{task:?}"
    );
    let mut rules = task[2..4].to_vec();
    rules.sort();
    assert_eq!(
        rules,
        vec![
            "- Hard rules:\n  1. Never read the live data folder.\n  2. No real providers in tests.",
            "- Run tests with --all-features.",
        ]
    );
    assert!(task[4].contains("core work"), "{task:?}");
    assert!(!task.iter().any(|text| text.contains("Never start the app")));
    assert_eq!(
        section_texts(&fx, None, PackSectionKind::Rules).await,
        vec!["- Project rule"]
    );
}

#[tokio::test]
async fn long_safety_rules_are_cut_and_leave_room_for_the_task() {
    let fx = fx().await;
    let long = "Never do this. ".repeat(200);
    activate_text(&fx, "Hard rules", &long, RuleScope::Project, &[]).await;
    activate_text(&fx, "Short", "Never push.", RuleScope::Project, &["safety"]).await;

    for budget in [None, Some(500)] {
        let task = section_texts(&fx, budget, PackSectionKind::Task).await;
        assert!(task.iter().any(|text| text == "- Never push."), "{task:?}");
        assert!(
            task.iter()
                .any(|text| text.contains("… (rest: get_memory_record ")),
            "{task:?}"
        );
        assert!(
            task.iter().any(|text| text.contains("core work")),
            "{task:?}"
        );
        let safety: usize = task[2..4].iter().map(|text| text.chars().count()).sum();
        assert!(safety <= 2000, "{safety}");
    }
}

#[tokio::test]
async fn safety_rules_that_do_not_fit_are_counted() {
    let fx = fx().await;
    for index in 0..20 {
        let body = format!("Never {index}: {}", "x".repeat(400));
        activate_text(
            &fx,
            &format!("Rule {index}"),
            &body,
            RuleScope::Project,
            &["safety"],
        )
        .await;
    }
    for (budget, limit) in [(None, 2000), (Some(500), 250)] {
        let task = section_texts(&fx, budget, PackSectionKind::Task).await;
        assert!(task[0].starts_with("Never read, cat, grep"), "{task:?}");
        assert!(
            task.iter().any(|text| text.contains("core work")),
            "{task:?}"
        );
        let count = task
            .iter()
            .position(|text| text.contains("more safety rules"))
            .expect("count line");
        let rules: usize = task[2..count].iter().map(|text| text.chars().count()).sum();
        assert!(rules > 0 && rules <= limit, "{rules} {task:?}");
    }
}
