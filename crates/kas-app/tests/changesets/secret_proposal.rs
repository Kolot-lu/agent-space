//! Secrets proposed by agents: the value waits in a vault slot until the user decides.

use super::support::{Fx, agent_author, fixture};
use kas_app::ports::{FeedRepo, SecretRepo, SecretStore};
use kas_app::testing::FakeSecretRepo;
use kas_app::{AppError, NewSecret, SecretProposal, SecretRedaction};
use kas_domain::{
    AutonomyMode, AutonomyPolicy, Budget, ChangeKind, Changeset, ItemStatus, PendingSecretId,
    SecretEnv, SecretKey, SecretName, SecretScope, SecretValue,
};
use std::sync::Arc;

const VALUE: &str = "EXAMPLE_LOCAL_DB_placeholder_7f3a";
const OLD: &str = "EXAMPLE_OLD_placeholder_2c9d";

fn proposal(fx: &Fx) -> SecretProposal {
    SecretProposal {
        name: SecretName::new("LOCAL_DB_URL").expect("name"),
        description: "local dev database".into(),
        scope: SecretScope::Repo { repo: fx.repo },
        env: SecretEnv::new("dev").expect("env"),
        reason: None,
    }
}

async fn propose_value(fx: &Fx) -> Changeset {
    fx.service
        .propose_secret(
            fx.project,
            agent_author(fx),
            proposal(fx),
            SecretValue::new(VALUE).expect("value"),
        )
        .await
        .expect("propose")
}

fn slot(sheet: &Changeset) -> PendingSecretId {
    let slot = match sheet.items()[0].kind() {
        ChangeKind::ProposeSecret { pending, .. } => Some(*pending),
        _ => None,
    };
    slot.expect("propose_secret item")
}

fn slot_value(fx: &Fx, slot: PendingSecretId) -> Option<String> {
    fx.vault
        .get(&SecretKey::pending(slot))
        .expect("vault")
        .map(|value| value.expose().to_owned())
}

async fn stored_value(fx: &Fx) -> Option<String> {
    let listed = fx.secrets.list(fx.project, None, None).await.expect("list");
    let secret = listed
        .iter()
        .find(|item| item.name().as_str() == "LOCAL_DB_URL")?;
    fx.vault
        .get(&secret.key())
        .expect("vault")
        .map(|value| value.expose().to_owned())
}

#[tokio::test]
async fn value_stays_out_of_changeset_feed_and_events() {
    let fx = fixture().await;
    let sheet = propose_value(&fx).await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Pending));
    assert_eq!(slot_value(&fx, slot(&sheet)).as_deref(), Some(VALUE));
    let stored = fx.service.get(fx.project, sheet.id()).await.expect("get");
    assert!(
        !serde_json::to_string(&stored)
            .expect("json")
            .contains(VALUE)
    );
    let feed = fx.feed.list(fx.project, None, 50).await.expect("feed");
    assert!(!feed.is_empty() && feed.iter().all(|entry| !entry.text().contains(VALUE)));
    let events = format!("{:?}", fx.bus.published());
    assert!(!events.contains(VALUE));
    assert_eq!(stored_value(&fx).await, None);
}

#[tokio::test]
async fn approve_creates_the_secret_and_clears_the_slot() {
    let fx = fixture().await;
    let sheet = propose_value(&fx).await;
    let done = fx
        .service
        .approve(fx.project, sheet.id(), None)
        .await
        .expect("approve");
    assert!(matches!(done.items()[0].status(), ItemStatus::Applied));
    assert_eq!(stored_value(&fx).await.as_deref(), Some(VALUE));
    assert_eq!(slot_value(&fx, slot(&sheet)), None);
    fx.service
        .undo(fx.project, sheet.id(), None)
        .await
        .expect("undo");
    assert_eq!(stored_value(&fx).await, None);
}

#[tokio::test]
async fn reject_deletes_the_pending_value() {
    let fx = fixture().await;
    let sheet = propose_value(&fx).await;
    fx.service
        .reject(fx.project, sheet.id(), None)
        .await
        .expect("reject");
    assert_eq!(slot_value(&fx, slot(&sheet)), None);
    assert_eq!(stored_value(&fx).await, None);
}

#[tokio::test]
async fn new_value_for_an_existing_secret_can_be_undone() {
    let fx = fixture().await;
    let base = proposal(&fx);
    let new = NewSecret {
        name: base.name,
        description: base.description,
        scope: base.scope,
        env: base.env,
        roles: None,
    };
    let existing = fx
        .secrets
        .create(fx.project, new, SecretValue::new(OLD).expect("old"))
        .await
        .expect("create");
    let sheet = propose_value(&fx).await;
    assert!(matches!(
        sheet.items()[0].kind(),
        ChangeKind::ProposeSecret { existing: Some(id), .. } if *id == existing.id()
    ));
    fx.service
        .approve(fx.project, sheet.id(), None)
        .await
        .expect("approve");
    assert_eq!(stored_value(&fx).await.as_deref(), Some(VALUE));
    fx.service
        .undo(fx.project, sheet.id(), None)
        .await
        .expect("undo");
    assert_eq!(stored_value(&fx).await.as_deref(), Some(OLD));
    assert_eq!(slot_value(&fx, slot(&sheet)), None);
}

#[tokio::test]
async fn auto_autonomy_still_waits_for_the_user() {
    let fx = fixture().await;
    let auto = AutonomyPolicy::new(AutonomyMode::Auto, 3, Budget::default()).expect("policy");
    fx.autonomy
        .set_policy(fx.project, auto)
        .await
        .expect("auto");
    let sheet = propose_value(&fx).await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Pending));
    assert_eq!(stored_value(&fx).await, None);
}

#[tokio::test]
async fn generic_propose_refuses_secret_items() {
    let fx = fixture().await;
    let kind = ChangeKind::ProposeSecret {
        name: SecretName::new("LOCAL_DB_URL").expect("name"),
        description: String::new(),
        scope: SecretScope::Project,
        env: SecretEnv::default_env(),
        pending: "00000000-0000-4000-8000-000000000001"
            .parse()
            .expect("slot"),
        existing: None,
    };
    let err = fx
        .service
        .propose(fx.project, agent_author(&fx), "sneak".into(), vec![kind])
        .await
        .expect_err("refused");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn redaction_masks_a_pending_value() {
    let fx = fixture().await;
    let sheet = propose_value(&fx).await;
    let redaction = SecretRedaction::new(
        Arc::new(FakeSecretRepo::new()) as Arc<dyn SecretRepo>,
        Arc::clone(&fx.vault) as Arc<dyn SecretStore>,
        Arc::clone(&fx.deps.agents),
    );
    redaction.bind_changesets(Arc::clone(&fx.changeset_repo) as _);
    let redactor = redaction.ensure(fx.project).await.expect("redactor");
    assert!(!redactor.redact(&format!("db={VALUE}")).contains(VALUE));
    fx.service
        .reject(fx.project, sheet.id(), None)
        .await
        .expect("reject");
    redaction.mark_stale(fx.project);
    let redactor = redaction.ensure(fx.project).await.expect("rebuilt");
    assert!(redactor.redact(&format!("db={VALUE}")).contains(VALUE));
}
