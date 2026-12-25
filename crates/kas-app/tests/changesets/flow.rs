//! Approve, reject, retry and undo flows.

use super::support::{agent_author, fixture, import_kind, propose, role, sensitive_kind};
use kas_app::ports::ChangesetRepo;
use kas_app::testing::sample_model;
use kas_app::{NewSecret, RuleInput};
use kas_domain::{
    AutonomyMode, AutonomyPolicy, Budget, ChangeAuthor, ChangeKind, Changeset, ChangesetId,
    ItemStatus, RecordStatus, RuleScope, SecretEnv, SecretName, SecretScope, SecretValue, UndoData,
};
use time::OffsetDateTime;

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
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "decide",
        vec![sensitive_kind(3), sensitive_kind(4)],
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

    let pending = propose(
        &fx,
        agent_author(&fx),
        "reject all",
        vec![sensitive_kind(5)],
    )
    .await;
    let rejected = fx
        .service
        .reject(fx.project, pending.id(), None)
        .await
        .expect("reject all");
    assert!(matches!(rejected.items()[0].status(), ItemStatus::Rejected));

    let all = propose(
        &fx,
        agent_author(&fx),
        "all",
        vec![sensitive_kind(6), sensitive_kind(7)],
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
}

/// Stores a changeset the way an older version wrote it, bypassing propose.
async fn store_legacy(fx: &super::support::Fx, kinds: Vec<ChangeKind>) -> Changeset {
    let policy = fx.autonomy.get(fx.project).await.expect("policy").policy;
    let sheet = Changeset::new(
        ChangesetId::from_uuid(uuid::Uuid::from_u128(0x1e9)),
        fx.project,
        ChangeAuthor::System,
        "onboarding".into(),
        kinds,
        &policy,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("sheet");
    fx.changeset_repo.save(&sheet).await.expect("save");
    sheet
}

#[tokio::test]
async fn new_import_items_are_refused() {
    let fx = fixture().await;
    let err = fx
        .service
        .propose(
            fx.project,
            ChangeAuthor::User,
            "import".into(),
            vec![import_kind(&fx)],
        )
        .await
        .expect_err("refused");
    assert!(err.to_string().contains("was removed"), "{err}");
}

#[tokio::test]
async fn legacy_import_item_fails_on_approve_and_can_be_rejected() {
    let fx = fixture().await;
    let sheet = store_legacy(&fx, vec![import_kind(&fx), import_kind(&fx)]).await;
    let approved = fx
        .service
        .approve(fx.project, sheet.id(), Some(0))
        .await
        .expect("approve");
    match approved.items()[0].status() {
        ItemStatus::Failed { error } => assert!(error.contains("was removed"), "{error}"),
        other => panic!("expected Failed, got {other:?}"),
    }
    let rejected = fx
        .service
        .reject(fx.project, sheet.id(), Some(1))
        .await
        .expect("reject");
    assert!(matches!(rejected.items()[1].status(), ItemStatus::Rejected));
    assert_no_secrets(&fx).await;
}

#[tokio::test]
async fn legacy_applied_import_can_still_be_undone() {
    let fx = fixture().await;
    let secret = fx
        .secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new("API_KEY").expect("name"),
                description: "imported earlier".into(),
                scope: SecretScope::Repo { repo: fx.repo },
                env: SecretEnv::default_env(),
                roles: None,
            },
            SecretValue::new("EXAMPLE_KEY_placeholder").expect("value"),
        )
        .await
        .expect("create");
    let mut sheet = store_legacy(&fx, vec![import_kind(&fx)]).await;
    sheet
        .mark(
            0,
            ItemStatus::Applied,
            Some(UndoData::DeleteSecrets {
                secrets: vec![secret.id()],
            }),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("mark");
    fx.changeset_repo.save(&sheet).await.expect("save");
    let undone = fx
        .service
        .undo(fx.project, sheet.id(), None)
        .await
        .expect("undo");
    assert!(matches!(undone.items()[0].status(), ItemStatus::Undone));
    assert_no_secrets(&fx).await;
}

#[tokio::test]
async fn undo_restores_models_autonomy_and_rules() {
    let fx = fixture().await;
    fx.settings
        .set_role_override(fx.project, role(), Some(sample_model()))
        .await
        .expect("seed override");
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

async fn assert_no_secrets(fx: &super::support::Fx) {
    let listed = fx.secrets.list(fx.project, None, None).await.expect("list");
    assert!(listed.is_empty(), "{listed:?}");
}
