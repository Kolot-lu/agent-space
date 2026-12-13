//! Behaviour suite for [`PermissionRepo`].

use crate::ports::{Clock, IdGen, PermissionRepo};
use crate::testing::suites::helpers::unwrap_ok;
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::{
    AgentId, Answerer, PermissionOption, PermissionOptionKind, PermissionRequest,
    PermissionRequestId, PermissionStatus,
};
use std::time::Duration;
use time::OffsetDateTime;

fn sample_request(
    id: PermissionRequestId,
    agent: AgentId,
    created_at: OffsetDateTime,
) -> Option<PermissionRequest> {
    let choices = [
        ("yes", "Allow this call", PermissionOptionKind::AllowOnce),
        ("no", "Reject this call", PermissionOptionKind::RejectOnce),
    ]
    .into_iter()
    .map(|(id, label, kind)| PermissionOption {
        id: id.into(),
        label: label.into(),
        kind,
    })
    .collect();
    unwrap_ok(PermissionRequest::new(
        id,
        agent,
        "Write".into(),
        "Modify a tracked file".into(),
        choices,
        created_at,
    ))
}

/// Runs the generic [`PermissionRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn PermissionRepo) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH + time::Duration::hours(1));
    let agent_a = AgentId::from_uuid(ids.next_uuid());
    let agent_b = AgentId::from_uuid(ids.next_uuid());
    let missing = PermissionRequestId::from_uuid(ids.next_uuid());

    assert!(matches!(repo.get(missing).await, Ok(None)));

    let id_old = PermissionRequestId::from_uuid(ids.next_uuid());
    let id_new = PermissionRequestId::from_uuid(ids.next_uuid());
    let id_answered = PermissionRequestId::from_uuid(ids.next_uuid());
    let id_other = PermissionRequestId::from_uuid(ids.next_uuid());

    let Some(oldest) = sample_request(id_old, agent_a, clock.now()) else {
        return;
    };
    clock.advance(Duration::from_secs(5));
    let Some(mut answered) = sample_request(id_answered, agent_a, clock.now()) else {
        return;
    };
    clock.advance(Duration::from_secs(5));
    let Some(newest) = sample_request(id_new, agent_a, clock.now()) else {
        return;
    };
    let Some(other_agent) = sample_request(id_other, agent_b, clock.now()) else {
        return;
    };

    assert!(answered.answer("yes", Answerer::User).is_ok());
    assert!(repo.save(&newest).await.is_ok());
    assert!(repo.save(&oldest).await.is_ok());
    assert!(repo.save(&answered).await.is_ok());
    assert!(repo.save(&other_agent).await.is_ok());

    let pending = repo.list_pending(&[agent_a]).await;
    assert!(pending.is_ok());
    if let Ok(requests) = pending {
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].id(), id_old);
        assert_eq!(requests[1].id(), id_new);
    }

    let mut updated = oldest.clone();
    assert!(updated.cancel().is_ok());
    assert!(repo.save(&updated).await.is_ok());
    let round_trip = repo.get(id_old).await;
    assert!(matches!(
        round_trip,
        Ok(Some(ref request)) if matches!(request.status(), PermissionStatus::Cancelled)
    ));
}
