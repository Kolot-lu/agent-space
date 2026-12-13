//! Explicit permission-request resolution, shared by the user-driven API and the connector's
//! own auto-resolution path in [`super::delivery`].

use super::{AgentService, load_agent, save_agent, session_from_map};
use crate::ports::AgentSession;
use crate::{AppError, AppEvent, AppResult, Deps};
use as_domain::{
    AgentCommand, AgentId, AgentStatus, Answerer, PermissionRequest, PermissionRequestId,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

impl AgentService {
    /// Answers a pending permission request and notifies the live session.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider failures.
    pub async fn answer_permission(
        &self,
        request: PermissionRequestId,
        option_id: String,
        by: Answerer,
    ) -> AppResult<PermissionRequest> {
        resolve_permission(&self.deps, &self.sessions, request, option_id, by).await
    }
}

pub(super) async fn resolve_permission(
    deps: &Deps,
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    request_id: PermissionRequestId,
    option_id: String,
    by: Answerer,
) -> AppResult<PermissionRequest> {
    let mut request =
        deps.permissions
            .get(request_id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "permission_request",
                id: request_id.to_string(),
            })?;
    request.answer(&option_id, by)?;
    deps.permissions.save(&request).await?;
    deps.bus.publish(AppEvent::PermissionSaved {
        request: request.clone(),
    });
    let agent_id = request.agent_id();
    if let Some(session) = session_from_map(sessions, agent_id) {
        session.answer_permission(request_id, &option_id).await?;
    }
    let mut agent = load_agent(deps, agent_id).await?;
    if matches!(agent.status(), AgentStatus::WaitingPermission) {
        agent.apply(AgentCommand::PermissionResolved)?;
        save_agent(deps, agent).await?;
    }
    Ok(request)
}
