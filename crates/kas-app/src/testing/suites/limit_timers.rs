//! Behaviour suite for [`LimitTimerRepo`].

use crate::ports::{LimitState, LimitTimerRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{AgentId, LimitKind, ProviderId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic limit-timer checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(repo: &dyn LimitTimerRepo) {
    let Some(provider) = unwrap_ok(ProviderId::new("claude")) else {
        return;
    };
    assert!(matches!(unwrap_ok(repo.get(&provider).await), Some(None)));
    assert!(matches!(unwrap_ok(repo.list().await), Some(list) if list.is_empty()));

    let agent_a = AgentId::from_uuid(Uuid::from_u128(1));
    let agent_b = AgentId::from_uuid(Uuid::from_u128(2));
    let resets = OffsetDateTime::UNIX_EPOCH + Duration::hours(1);
    let next = resets + Duration::seconds(30);
    let state = LimitState {
        provider: provider.clone(),
        kind: LimitKind::Window5h,
        resets_at: Some(resets),
        next_check_at: next,
        attempt: 0,
        agents: vec![agent_a, agent_b],
    };
    assert!(repo.save(&state).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get(&provider).await).flatten(),
        Some(state.clone())
    );
    assert_eq!(unwrap_ok(repo.list().await), Some(vec![state.clone()]));

    let mut updated = state;
    updated.attempt = 2;
    updated.kind = LimitKind::Weekly;
    assert!(repo.save(&updated).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get(&provider).await).flatten(),
        Some(updated)
    );

    assert!(repo.delete(&provider).await.is_ok());
    assert!(matches!(unwrap_ok(repo.get(&provider).await), Some(None)));
    assert!(repo.delete(&provider).await.is_ok());
}
