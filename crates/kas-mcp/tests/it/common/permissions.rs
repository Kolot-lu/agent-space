//! Pending permission-request fixtures for MCP integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::fixture::Fixture;
use kas_domain::{
    AgentId, PermissionOption, PermissionOptionKind, PermissionRequest, PermissionRequestId,
};
use time::OffsetDateTime;

/// Stores a pending Bash permission request and returns its id.
pub(crate) async fn save_pending_allow(fx: &Fixture, agent: AgentId) -> PermissionRequestId {
    let request_id = PermissionRequestId::from_uuid(fx.app.deps().ids.next_uuid());
    let request = PermissionRequest::new(
        request_id,
        agent,
        "Bash".into(),
        "run ls".into(),
        vec![PermissionOption {
            id: "allow".into(),
            label: "ok".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("request");
    fx.app
        .deps()
        .permissions
        .save(&request)
        .await
        .expect("save permission");
    request_id
}
