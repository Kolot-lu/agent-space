//! ACP permission requests: own MCP tools auto-allow, reads of the user's `.env*` files are
//! refused, everything else waits on the sink.

use super::env_guard;
use super::map;
use super::mcp_calls::McpCalls;
use agent_client_protocol::v1::schema::{
    PermissionOptionId, PermissionOptionKind as AcpOptionKind, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SelectedPermissionOutcome,
};
use kas_app::EventSink;
use kas_domain::{EnvReadPolicy, PermissionRequestId};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, oneshot};
use uuid::Uuid;

pub(super) async fn handle_permission_request(
    request: RequestPermissionRequest,
    responder: agent_client_protocol::v1::Responder<RequestPermissionResponse>,
    sink: &Arc<dyn EventSink>,
    pending: &Arc<Mutex<HashMap<PermissionRequestId, oneshot::Sender<String>>>>,
    env_policy: &EnvReadPolicy,
    mcp_calls: &McpCalls,
) -> Result<(), agent_client_protocol::Error> {
    if env_guard::touches_protected(&request, env_policy) {
        tracing::warn!("refused a tool call on a protected .env file");
        let outcome = env_guard::reject_option(&request).map_or(
            RequestPermissionOutcome::Cancelled,
            |option_id| {
                RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                    PermissionOptionId::new(option_id),
                ))
            },
        );
        return responder.respond(RequestPermissionResponse::new(outcome));
    }
    let mut prompt = map::map_permission_prompt(&request);
    if prompt.mcp_server.is_none() {
        prompt.mcp_server = mcp_calls.server_of(&request.tool_call.tool_call_id.0);
    }
    // Own MCP tools must never wait on the user, nor show up in Needs you: answer at the wire.
    if prompt.is_own_mcp_tool()
        && let Some(option_id) = first_allow_option_id(&request)
    {
        return responder.respond(selected_permission_response(option_id));
    }
    // Wait on the id before announcing it: the policy may answer before the sink returns.
    let request_id = PermissionRequestId::from_uuid(Uuid::now_v7());
    let (tx, rx) = oneshot::channel();
    pending.lock().await.insert(request_id, tx);
    if let Err(err) = sink.request_permission(request_id, prompt).await {
        tracing::warn!(%err, "could not record a permission request; cancelling it");
        pending.lock().await.remove(&request_id);
        return responder.respond(RequestPermissionResponse::new(
            RequestPermissionOutcome::Cancelled,
        ));
    }
    let response = match rx.await {
        Ok(option_id) => selected_permission_response(option_id),
        Err(_) => RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled),
    };
    responder.respond(response)
}

fn first_allow_option_id(request: &RequestPermissionRequest) -> Option<String> {
    request.options.iter().find_map(|option| {
        matches!(
            option.kind,
            AcpOptionKind::AllowOnce | AcpOptionKind::AllowAlways
        )
        .then(|| option.option_id.0.to_string())
    })
}

fn selected_permission_response(option_id: String) -> RequestPermissionResponse {
    RequestPermissionResponse::new(RequestPermissionOutcome::Selected(
        SelectedPermissionOutcome::new(PermissionOptionId::new(option_id)),
    ))
}
