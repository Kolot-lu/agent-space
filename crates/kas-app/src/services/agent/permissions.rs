//! Explicit permission-request resolution, shared by the user-driven API and the connector's
//! own auto-resolution path in [`super::delivery`].

use super::{AgentService, load_agent, save_agent, session_from_map};
use crate::ports::{AgentSession, PermissionPrompt};
use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentStatus, Answerer, PermissionMode, PermissionOptionKind,
    PermissionRequest, PermissionRequestId, ProjectId,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

impl AgentService {
    /// Pending permission requests for every agent in `project`, oldest first.
    ///
    /// # Errors
    /// Returns storage failures from the agent or permission repositories.
    pub async fn list_pending_permissions(
        &self,
        project: ProjectId,
    ) -> AppResult<Vec<PermissionRequest>> {
        let agents = self.deps.agents.list_by_project(project).await?;
        let ids: Vec<AgentId> = agents.iter().map(Agent::id).collect();
        self.deps.permissions.list_pending(&ids).await
    }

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

    /// Changes an agent's permission mode; applies it to the live session first when there is one.
    ///
    /// Without a live session the stored mode is used at the next launch (`spawn` / `restart`
    /// already pass [`Agent::permission_mode`] into [`crate::ports::LaunchSpec`]).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, or provider failures when a live
    /// session rejects the change (stored mode is left unchanged).
    pub async fn set_permission_mode(&self, id: AgentId, mode: PermissionMode) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        if let Some(session) = session_from_map(&self.sessions, id) {
            session.set_permission_mode(mode).await?;
        }
        agent.set_permission_mode(mode);
        self.save_agent(agent).await?;
        apply_policy_to_pending(&self.deps, &self.sessions, id, mode).await?;
        // Answering pending requests may have moved the agent out of WaitingPermission.
        self.load_agent(id).await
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

/// Re-runs [`policy_auto_option`] over this agent's pending requests (Manual answers none).
async fn apply_policy_to_pending(
    deps: &Deps,
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    agent_id: AgentId,
    mode: PermissionMode,
) -> AppResult<()> {
    if matches!(mode, PermissionMode::Manual) {
        return Ok(());
    }
    let pending = deps.permissions.list_pending(&[agent_id]).await?;
    for request in pending {
        let prompt = prompt_from_request(&request);
        let Some(option_id) = policy_auto_option(mode, &prompt) else {
            continue;
        };
        resolve_permission(deps, sessions, request.id(), option_id, Answerer::Policy).await?;
    }
    Ok(())
}

fn prompt_from_request(request: &PermissionRequest) -> PermissionPrompt {
    PermissionPrompt {
        tool_title: request.tool_title().to_owned(),
        description: request.description().to_owned(),
        options: request.options().to_vec(),
    }
}

/// Picks an allow option when the agent's mode auto-answers this prompt; `None` leaves it pending.
pub(super) fn policy_auto_option(
    mode: PermissionMode,
    prompt: &PermissionPrompt,
) -> Option<String> {
    let allow = first_allow_option(prompt)?;
    match mode {
        PermissionMode::Manual => None,
        PermissionMode::Auto => Some(allow),
        PermissionMode::AcceptEdits => {
            if looks_like_edit(prompt) {
                Some(allow)
            } else {
                None
            }
        }
    }
}

fn first_allow_option(prompt: &PermissionPrompt) -> Option<String> {
    prompt.options.iter().find_map(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
        )
        .then(|| option.id.clone())
    })
}

const EDIT_MARKERS: [&str; 3] = ["edit", "write", "apply_patch"];

fn looks_like_edit(prompt: &PermissionPrompt) -> bool {
    let title = prompt.tool_title.to_ascii_lowercase();
    let description = prompt.description.to_ascii_lowercase();
    EDIT_MARKERS
        .iter()
        .any(|marker| title.contains(marker) || description.contains(marker))
}
