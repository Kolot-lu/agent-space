//! Explicit permission-request resolution, shared by the user-driven API and the connector's
//! own auto-resolution path in [`super::delivery`].

use super::update::update_agent;
use super::{AgentService, session_from_map};
use crate::ports::{AgentSession, PermissionPrompt};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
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
        scope: ProjectScope,
        request: PermissionRequestId,
        option_id: String,
        by: Answerer,
    ) -> AppResult<PermissionRequest> {
        let agent = self.require_permission_scope(scope, request).await?;
        // One after the other with a pause, which closes the request: the answer either
        // reaches the session first or finds the request gone.
        let gate = self.liveness.session_lock(agent);
        let _held = gate.lock().await;
        resolve_permission(&self.deps, &self.sessions, request, option_id, by).await
    }

    async fn require_permission_scope(
        &self,
        scope: ProjectScope,
        request_id: PermissionRequestId,
    ) -> AppResult<AgentId> {
        let request = self
            .deps
            .permissions
            .get(request_id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "permission_request",
                id: request_id.to_string(),
            })?;
        let hidden = || AppError::NotFound {
            entity: "permission_request",
            id: request_id.to_string(),
        };
        let agent = self.load_agent(request.agent_id()).await.map_err(|err| {
            if matches!(err, AppError::NotFound { .. }) {
                hidden()
            } else {
                err
            }
        })?;
        scope
            .check(agent)
            .map(|agent| agent.id())
            .map_err(|_| hidden())
    }

    /// Changes an agent's permission mode: stores it and re-applies policy to pending requests
    /// first, then best-effort notifies the live session.
    ///
    /// Pending cards must resolve as soon as the user picks Full auto, even if the provider is
    /// still blocked on a permission answer and cannot confirm `session/set_config_option`.
    /// Without a live session the stored mode is used at the next launch (`spawn` / `restart`
    /// already pass [`Agent::permission_mode`] into [`crate::ports::LaunchSpec`]).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, or storage / domain failures
    /// while saving or answering pending requests. Live-session update failures are logged and
    /// do not roll back the stored mode.
    pub async fn set_permission_mode(
        &self,
        scope: ProjectScope,
        id: AgentId,
        mode: PermissionMode,
    ) -> AppResult<Agent> {
        self.load_scoped_agent(scope, id).await?;
        let change = move |agent: &mut Agent| {
            agent.set_permission_mode(mode);
            Ok(())
        };
        let agent = self.update_agent(id, change).await?;
        let guarded = agent
            .workspace()
            .is_some_and(|workspace| !workspace.read_only_checkouts().is_empty());
        apply_policy_to_pending(&self.deps, &self.sessions, id, mode, guarded).await?;
        if let Some(session) = session_from_map(&self.sessions, id)
            && let Err(err) = session.set_permission_mode(mode).await
        {
            tracing::warn!(%id, error = %err, "live permission mode update failed");
        }
        // Answering pending requests may have moved the agent out of WaitingPermission.
        self.load_agent(id).await
    }
}

/// Cancels the pending requests of `agents`: nobody waits for their answers any more.
pub(super) async fn close_pending(deps: &Deps, agents: &[AgentId]) -> AppResult<()> {
    for request in deps.permissions.list_pending(agents).await? {
        cancel_request(deps, request).await?;
    }
    Ok(())
}

/// Stores `request` as cancelled and tells listeners.
pub(super) async fn cancel_request(deps: &Deps, mut request: PermissionRequest) -> AppResult<()> {
    request.cancel()?;
    deps.permissions.save(&request).await?;
    deps.bus.publish(AppEvent::PermissionSaved { request });
    Ok(())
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
    // Stored before the session hears it: the agent goes on at once, and a session that no
    // longer knows the request must not leave it waiting.
    update_agent(deps, agent_id, |agent| {
        if matches!(agent.status(), AgentStatus::WaitingPermission) {
            agent.apply(AgentCommand::PermissionResolved)?;
        }
        Ok(())
    })
    .await?;
    if let Some(session) = session_from_map(sessions, agent_id) {
        session.answer_permission(request_id, &option_id).await?;
    }
    Ok(request)
}

/// Re-runs [`policy_auto_option`] over this agent's pending requests (Manual answers none).
///
/// With `guarded` (the agent holds read-only snapshots) edit-like requests stay pending.
async fn apply_policy_to_pending(
    deps: &Deps,
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    agent_id: AgentId,
    mode: PermissionMode,
    guarded: bool,
) -> AppResult<()> {
    if matches!(mode, PermissionMode::Manual) {
        return Ok(());
    }
    let pending = deps.permissions.list_pending(&[agent_id]).await?;
    for request in pending {
        let prompt = prompt_from_request(&request);
        // Pending rows keep no paths, so an edit cannot be checked against read-only snapshots.
        if guarded && looks_like_edit(&prompt) {
            continue;
        }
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
        // Pending rows do not store MCP identity; only live prompts carry it.
        mcp_server: None,
        paths: Vec::new(),
    }
}

/// Picks an allow option when the agent's mode auto-answers this prompt; `None` leaves it pending.
///
/// Own MCP tools ([`PermissionPrompt::is_own_mcp_tool`]) are always allowed in every mode.
pub(super) fn policy_auto_option(
    mode: PermissionMode,
    prompt: &PermissionPrompt,
) -> Option<String> {
    let allow = first_allow_option(prompt)?;
    if prompt.is_own_mcp_tool() {
        return Some(allow);
    }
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

/// First allow-once / allow-always option id, if any.
#[must_use]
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

pub(super) fn looks_like_edit(prompt: &PermissionPrompt) -> bool {
    let title = prompt.tool_title.to_ascii_lowercase();
    let description = prompt.description.to_ascii_lowercase();
    EDIT_MARKERS
        .iter()
        .any(|marker| title.contains(marker) || description.contains(marker))
}
