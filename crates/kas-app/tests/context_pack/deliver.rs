//! [`ContextService::deliver`] stores a snapshot when wired and always sends the Note.

use super::support::{create_task, pack_fx, spec_with_files};
use kas_app::services::{ContextService, MailboxService};
use kas_app::testing::{FakeContextSnapshotRepo, sample_worker};
use kas_app::{ContextSnapshotRepo, MessageDeliverer, NoopDeliverer, ProjectScope};
use kas_domain::{AgentId, MessageKind};
use std::sync::Arc;

#[tokio::test]
async fn deliver_stores_snapshot_and_sends_the_same_note() {
    let mut fx = pack_fx().await;
    let (from, to) = save_agents(&fx).await;
    let (snapshots, mailbox) = wire_snapshots(&mut fx);
    let task = create_task(&fx, "Ship it", spec_with_files(&[])).await;
    let expected = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    let heading = format!("Task context for {}", task.title().as_str());
    let delivered = fx
        .context
        .deliver(ProjectScope::Owner, task.id(), to, from)
        .await
        .expect("deliver");
    assert_eq!(delivered.task, expected.task);
    assert_eq!(delivered.render(), expected.render());
    let stored = snapshots
        .latest(task.id())
        .await
        .expect("latest")
        .expect("row");
    assert_eq!(stored.agent, to);
    assert_eq!(stored.pack.render(), expected.render());
    let start = fx
        .context
        .at_start(ProjectScope::Owner, task.id())
        .await
        .expect("at_start");
    assert_eq!(start.as_ref().map(|row| row.agent), Some(to));
    let inbox = mailbox.inbox(to, false).await.expect("inbox");
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].kind(), MessageKind::Note);
    assert_eq!(inbox[0].subject(), heading);
    assert_eq!(inbox[0].body(), format!("{heading}\n{}", expected.render()));
}

#[tokio::test]
async fn deliver_without_snapshots_still_sends() {
    let mut fx = pack_fx().await;
    let (from, to) = save_agents(&fx).await;
    let mailbox = mailbox(&fx);
    fx.context = ContextService::new(fx.deps.clone(), Arc::clone(&fx.memory))
        .with_mailbox(Arc::clone(&mailbox));
    let task = create_task(&fx, "Ship it", spec_with_files(&[])).await;
    fx.context
        .deliver(ProjectScope::Owner, task.id(), to, from)
        .await
        .expect("deliver");
    assert!(
        fx.context
            .at_start(ProjectScope::Owner, task.id())
            .await
            .expect("at_start")
            .is_none()
    );
    let inbox = mailbox.inbox(to, false).await.expect("inbox");
    assert_eq!(inbox.len(), 1);
    assert!(inbox[0].subject().starts_with("Task context for "));
}

#[tokio::test]
async fn deliver_failed_send_stores_no_snapshot() {
    let mut fx = pack_fx().await;
    let (from, _) = save_agents(&fx).await;
    let (snapshots, _) = wire_snapshots(&mut fx);
    let task = create_task(&fx, "Ship it", spec_with_files(&[])).await;
    let missing = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let err = fx
        .context
        .deliver(ProjectScope::Owner, task.id(), missing, from)
        .await
        .expect_err("send");
    assert!(matches!(err, kas_app::AppError::NotFound { .. }));
    assert!(snapshots.latest(task.id()).await.expect("latest").is_none());
}

#[tokio::test]
async fn deliver_to_foreign_assignee_matches_missing() {
    let mut fx = pack_fx().await;
    let (from, _) = save_agents(&fx).await;
    let _wired = wire_snapshots(&mut fx);
    let task = create_task(&fx, "Ship it", spec_with_files(&[])).await;
    let other = kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(7));
    let foreign = AgentId::from_uuid(fx.deps.ids.next_uuid());
    fx.deps
        .agents
        .save(&sample_worker(foreign, other, "foreign"))
        .await
        .expect("foreign");
    let missing = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let err_f = fx
        .context
        .deliver(ProjectScope::Owner, task.id(), foreign, from)
        .await
        .expect_err("foreign");
    let err_m = fx
        .context
        .deliver(ProjectScope::Owner, task.id(), missing, from)
        .await
        .expect_err("missing");
    super::same_missing::assert_same_missing(
        &err_f,
        &err_m,
        &foreign.to_string(),
        &missing.to_string(),
    );
}

fn wire_snapshots(
    fx: &mut super::support::PackFx,
) -> (Arc<FakeContextSnapshotRepo>, Arc<MailboxService>) {
    let snapshots = Arc::new(FakeContextSnapshotRepo::new());
    let mailbox = mailbox(fx);
    fx.context = ContextService::new(fx.deps.clone(), Arc::clone(&fx.memory))
        .with_snapshots(Arc::clone(&snapshots) as Arc<dyn ContextSnapshotRepo>)
        .with_mailbox(Arc::clone(&mailbox));
    (snapshots, mailbox)
}

fn mailbox(fx: &super::support::PackFx) -> Arc<MailboxService> {
    Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::new(NoopDeliverer) as Arc<dyn MessageDeliverer>,
    ))
}

async fn save_agents(fx: &super::support::PackFx) -> (AgentId, AgentId) {
    let from = save_agent(fx, "coord").await;
    let to = save_agent(fx, "worker").await;
    (from, to)
}

async fn save_agent(fx: &super::support::PackFx, name: &str) -> AgentId {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let agent = sample_worker(id, fx.project, name);
    fx.deps.agents.save(&agent).await.expect("agent");
    id
}
