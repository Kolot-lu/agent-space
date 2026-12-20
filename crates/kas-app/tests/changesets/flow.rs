//! Approve, reject, retry and undo flows.

use super::support::{agent_author, fixture, import_kind, plant_env, propose, role};
use kas_app::RuleInput;
use kas_app::testing::sample_model;
use kas_domain::{
    AutonomyMode, AutonomyPolicy, Budget, ChangeAuthor, ChangeKind, ItemStatus, RecordStatus,
    RuleScope,
};

fn rule(title: &str) -> RuleInput {
    RuleInput {
        title: title.into(),
        body: "body".into(),
        scope: RuleScope::Project,
        tags: Vec::new(),
        reason: None,
    }
}

#[tokio::test]
async fn approve_and_reject_one_or_all() {
    let fx = fixture().await;
    plant_env(&fx);
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "decide",
        vec![import_kind(&fx), import_kind(&fx)],
    )
    .await;
    let one = fx
        .service
        .approve(fx.project, sheet.id(), Some(0))
        .await
        .expect("approve one");
    assert!(matches!(one.items()[0].status(), ItemStatus::Applied));
    assert!(matches!(one.items()[1].status(), ItemStatus::Pending));
    let err = fx
        .service
        .approve(fx.project, sheet.id(), Some(0))
        .await
        .expect_err("not pending");
    assert!(matches!(err, kas_app::AppError::Domain(_)));
    fx.service
        .reject(fx.project, sheet.id(), Some(1))
        .await
        .expect("reject one");

    let all = propose(
        &fx,
        agent_author(&fx),
        "all",
        vec![import_kind(&fx), import_kind(&fx)],
    )
    .await;
    let approved = fx
        .service
        .approve(fx.project, all.id(), None)
        .await
        .expect("approve all");
    assert!(
        approved
            .items()
            .iter()
            .all(|item| matches!(item.status(), ItemStatus::Applied))
    );

    let pending = propose(&fx, agent_author(&fx), "reject all", vec![import_kind(&fx)]).await;
    let rejected = fx
        .service
        .reject(fx.project, pending.id(), None)
        .await
        .expect("reject all");
    assert!(matches!(rejected.items()[0].status(), ItemStatus::Rejected));
}

#[tokio::test]
async fn retry_import_after_the_file_appears() {
    let fx = fixture().await;
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "import later",
        vec![import_kind(&fx)],
    )
    .await;
    assert!(matches!(
        sheet.items()[0].status(),
        ItemStatus::Failed { .. }
    ));
    plant_env(&fx);
    let retried = fx
        .service
        .retry(fx.project, sheet.id(), 0)
        .await
        .expect("retry");
    assert!(matches!(retried.items()[0].status(), ItemStatus::Applied));
}

#[tokio::test]
async fn undo_restores_models_autonomy_rules_and_secrets() {
    let fx = fixture().await;
    fx.settings
        .set_role_override(fx.project, role(), Some(sample_model()))
        .await
        .expect("seed override");
    plant_env(&fx);
    let before = fx.autonomy.get(fx.project).await.expect("policy").policy;
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "undo me",
        vec![
            ChangeKind::SetRoleModel {
                role: role(),
                choice: None,
            },
            ChangeKind::ProposeRule {
                input: rule("Keep changesets classified"),
            },
            ChangeKind::SetAutonomy {
                policy: AutonomyPolicy::new(AutonomyMode::Manual, 2, Budget::default())
                    .expect("lower"),
            },
            import_kind(&fx),
        ],
    )
    .await;
    assert!(fx.settings.role_override(fx.project, &role()).is_none());
    let undone = fx
        .service
        .undo(fx.project, sheet.id(), None)
        .await
        .expect("undo");
    assert!(
        undone
            .items()
            .iter()
            .all(|item| matches!(item.status(), ItemStatus::Undone))
    );
    assert_eq!(
        fx.settings.role_override(fx.project, &role()),
        Some(sample_model())
    );
    assert_eq!(
        fx.autonomy.get(fx.project).await.expect("policy").policy,
        before
    );
    let listed = fx
        .secrets
        .list(fx.project, None, None)
        .await
        .expect("secrets");
    assert!(listed.is_empty(), "{listed:?}");
    let rules = fx
        .rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: vec![RecordStatus::Retired],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("rules");
    assert_eq!(rules.len(), 1);
}
