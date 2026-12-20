//! `ChangesetService` propose, approve, reject, retry and undo.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod flow;
mod support;

use kas_app::ports::FeedRepo;
use kas_app::testing::sample_model;
use kas_app::{AppError, AppEvent};
use kas_domain::{
    AutonomyMode, AutonomyPolicy, Budget, ChangeAuthor, ChangeClass, ChangeKind, ItemStatus,
};
use support::{agent_author, fixture, import_kind, plant_env, propose, role};

fn raise_auto() -> AutonomyPolicy {
    AutonomyPolicy::new(AutonomyMode::Auto, 3, Budget::default()).expect("policy")
}

fn applied(status: &ItemStatus) -> bool {
    matches!(status, ItemStatus::Applied)
}

async fn feed_and_events(fx: &support::Fx) -> (usize, usize) {
    let feed = fx
        .feed
        .list(fx.project, None, 50)
        .await
        .expect("feed")
        .len();
    let events = fx
        .bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::ChangesetChanged { .. }))
        .count();
    (feed, events)
}

#[tokio::test]
async fn agent_propose_leaves_sensitive_pending() {
    let fx = fixture().await;
    plant_env(&fx);
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "agent batch",
        vec![
            ChangeKind::StartIndexing,
            import_kind(&fx),
            ChangeKind::SetAutonomy {
                policy: raise_auto(),
            },
        ],
    )
    .await;
    assert!(applied(sheet.items()[0].status()));
    assert!(matches!(sheet.items()[1].status(), ItemStatus::Pending));
    assert!(matches!(sheet.items()[2].status(), ItemStatus::Pending));
    let secrets = fx.secrets.list(fx.project, None, None).await.expect("list");
    assert!(secrets.is_empty(), "{secrets:?}");
    assert!(
        sheet
            .items()
            .iter()
            .filter(|item| item.class() == ChangeClass::Sensitive)
            .all(|item| !applied(item.status()))
    );
}

#[tokio::test]
async fn user_propose_applies_every_item() {
    let fx = fixture().await;
    plant_env(&fx);
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "user batch",
        vec![
            ChangeKind::SetRoleModel {
                role: role(),
                choice: Some(sample_model()),
            },
            import_kind(&fx),
        ],
    )
    .await;
    assert!(sheet.items().iter().all(|item| applied(item.status())));
    assert_eq!(
        fx.settings.role_override(fx.project, &role()),
        Some(sample_model())
    );
}

#[tokio::test]
async fn failed_item_does_not_stop_later_items() {
    let fx = fixture().await;
    let bad = kas_domain::ModelChoice {
        provider: kas_domain::ProviderId::new("missing").expect("provider"),
        model: kas_domain::ModelId::new("none").expect("model"),
        reasoning_effort: None,
    };
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "partial",
        vec![
            ChangeKind::SetRoleModel {
                role: role(),
                choice: Some(bad),
            },
            ChangeKind::StartIndexing,
        ],
    )
    .await;
    assert!(matches!(
        sheet.items()[0].status(),
        ItemStatus::Failed { .. }
    ));
    assert!(applied(sheet.items()[1].status()));
}

#[tokio::test]
async fn other_project_changeset_is_not_found() {
    let fx = fixture().await;
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "owned",
        vec![ChangeKind::StartIndexing],
    )
    .await;
    let err = fx
        .service
        .get(fx.other, sheet.id())
        .await
        .expect_err("foreign");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "changeset",
            ..
        }
    ));
}

#[tokio::test]
async fn mutating_calls_write_one_feed_line_and_event() {
    let fx = fixture().await;
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "once",
        vec![
            ChangeKind::StartIndexing,
            ChangeKind::SetAutonomy {
                policy: raise_auto(),
            },
        ],
    )
    .await;
    assert_eq!(feed_and_events(&fx).await, (1, 1));
    fx.service
        .approve(fx.project, sheet.id(), Some(1))
        .await
        .expect("approve");
    assert_eq!(feed_and_events(&fx).await, (2, 2));
}
