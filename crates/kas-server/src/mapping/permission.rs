//! Permission-request DTOs.

use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, Answerer, PermissionOption, PermissionOptionKind, PermissionRequest,
    PermissionStatus,
};

use super::time::unix_millis;

/// Maps a domain permission request to the wire DTO.
#[must_use]
pub(crate) fn permission_request(request: &domain::PermissionRequest) -> PermissionRequest {
    PermissionRequest {
        id: wire::PermissionRequestId::new(request.id().to_string()),
        agent_id: wire::AgentId::new(request.agent_id().to_string()),
        tool_title: request.tool_title().to_owned(),
        description: request.description().to_owned(),
        options: request
            .options()
            .iter()
            .map(|option| PermissionOption {
                id: option.id.clone(),
                label: option.label.clone(),
                kind: match option.kind {
                    domain::PermissionOptionKind::AllowOnce => PermissionOptionKind::AllowOnce,
                    domain::PermissionOptionKind::AllowAlways => PermissionOptionKind::AllowAlways,
                    domain::PermissionOptionKind::RejectOnce => PermissionOptionKind::RejectOnce,
                    domain::PermissionOptionKind::RejectAlways => {
                        PermissionOptionKind::RejectAlways
                    }
                },
            })
            .collect(),
        status: match request.status() {
            domain::PermissionStatus::Pending => PermissionStatus::Pending,
            domain::PermissionStatus::Answered { option_id, by } => PermissionStatus::Answered {
                option_id: option_id.clone(),
                by: match by {
                    domain::Answerer::Policy => Answerer::Policy,
                    domain::Answerer::Coordinator => Answerer::Coordinator,
                    domain::Answerer::User => Answerer::User,
                },
            },
            domain::PermissionStatus::Cancelled => PermissionStatus::Cancelled,
        },
        created_at: unix_millis(request.created_at()),
    }
}
