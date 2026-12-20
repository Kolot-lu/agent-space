//! Rule mutations publish `RulesChanged` and proposals post a Question.

use super::support::{activate, fx, input, propose, question_count, rules_changed};
use kas_domain::RuleScope;

#[tokio::test]
async fn each_mutation_emits_rules_changed() {
    let fx = fx().await;
    let proposed = propose(&fx, "Watch me", RuleScope::Project).await;
    assert_eq!(rules_changed(&fx), 1);
    fx.rules
        .approve(fx.project, proposed.record.id(), None)
        .await
        .expect("approve");
    assert_eq!(rules_changed(&fx), 2);
    fx.rules
        .edit(
            fx.project,
            proposed.record.id(),
            input("Watched", "Watched", RuleScope::Project),
        )
        .await
        .expect("edit");
    assert_eq!(rules_changed(&fx), 3);
    let active = activate(&fx, "Retire me", RuleScope::Project).await;
    fx.rules
        .retire(fx.project, active.record.id(), None)
        .await
        .expect("retire");
    fx.rules
        .confirm(fx.project, proposed.record.id())
        .await
        .ok();
    assert!(rules_changed(&fx) >= 5);
}

#[tokio::test]
async fn proposal_posts_a_question_message() {
    let fx = fx().await;
    assert_eq!(question_count(&fx).await, 0);
    propose(&fx, "Please review", RuleScope::Project).await;
    assert_eq!(question_count(&fx).await, 1);
}

#[tokio::test]
async fn reject_and_user_add_emit_rules_changed() {
    let fx = fx().await;
    let proposed = propose(&fx, "Reject me", RuleScope::Project).await;
    fx.rules
        .reject(fx.project, proposed.record.id(), None)
        .await
        .expect("reject");
    fx.rules
        .add_by_user(
            fx.project,
            input("User rule", "User rule", RuleScope::Project),
        )
        .await
        .expect("add");
    assert!(rules_changed(&fx) >= 3);
}
