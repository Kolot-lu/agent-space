//! Event sink wiring: turn/permission/error/exit events from a live session into domain
//! commands, mailbox delivery and permission auto-resolution.

use super::permissions::resolve_permission;
use super::{load_agent, save_agent};
use crate::ports::{AgentSession, EventSink, PermissionPrompt};
use crate::{AppEvent, AppResult, Deps, MailboxService};
use as_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, Answerer, PermissionMode, PermissionOptionKind,
    PermissionRequest, PermissionRequestId,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(super) struct AgentEventSink {
    agent_id: AgentId,
    deps: Deps,
    mailbox: Arc<MailboxService>,
    sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
}

impl AgentEventSink {
    pub(super) fn new(
        agent_id: AgentId,
        deps: Deps,
        mailbox: Arc<MailboxService>,
        sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
    ) -> Self {
        Self {
            agent_id,
            deps,
            mailbox,
            sessions,
        }
    }
}

#[async_trait::async_trait]
impl EventSink for AgentEventSink {
    async fn emit(&self, kind: AgentEventKind) {
        let at = self.deps.clock.now();
        let Ok(event) = self
            .deps
            .event_log
            .append(self.agent_id, at, kind.clone())
            .await
        else {
            return;
        };
        self.deps
            .bus
            .publish(AppEvent::AgentEventAppended { event });
        match kind {
            AgentEventKind::TurnFinished { .. } => {
                let _ = apply_command(&self.deps, self.agent_id, AgentCommand::TurnFinished).await;
                // Detached: delivery may itself prompt this agent's session, which is this
                // live-session task's own caller for `TurnFinished` — awaiting it inline here
                // would self-deadlock-guard against that re-entrant prompt. Errors are logged,
                // not fatal, and never block the event stream.
                let mailbox = Arc::clone(&self.mailbox);
                let agent_id = self.agent_id;
                tokio::spawn(async move {
                    if let Err(err) = mailbox.on_turn_finished(agent_id).await {
                        tracing::warn!(%agent_id, %err, "mailbox delivery after turn finished failed");
                    }
                });
            }
            AgentEventKind::PermissionRequested { .. } => {
                let _ = apply_command(&self.deps, self.agent_id, AgentCommand::PermissionRequested)
                    .await;
            }
            AgentEventKind::Error { message } => {
                let _ = apply_command(
                    &self.deps,
                    self.agent_id,
                    AgentCommand::Fail { reason: message },
                )
                .await;
            }
            AgentEventKind::Exited { exit_code } => {
                let reason = match exit_code {
                    Some(code) => format!("process exited with code {code}"),
                    None => "process exited".to_owned(),
                };
                let _ =
                    apply_command(&self.deps, self.agent_id, AgentCommand::Fail { reason }).await;
            }
            _ => {}
        }
    }

    async fn request_permission(&self, prompt: PermissionPrompt) -> PermissionRequestId {
        match self.request_permission_inner(prompt).await {
            Ok(id) => id,
            Err(_) => PermissionRequestId::from_uuid(self.deps.ids.next_uuid()),
        }
    }
}

impl AgentEventSink {
    async fn request_permission_inner(
        &self,
        prompt: PermissionPrompt,
    ) -> AppResult<PermissionRequestId> {
        let id = PermissionRequestId::from_uuid(self.deps.ids.next_uuid());
        let request = PermissionRequest::new(
            id,
            self.agent_id,
            prompt.tool_title.clone(),
            prompt.description.clone(),
            prompt.options.clone(),
            self.deps.clock.now(),
        )?;
        self.deps.permissions.save(&request).await?;
        self.deps.bus.publish(AppEvent::PermissionSaved {
            request: request.clone(),
        });
        let at = self.deps.clock.now();
        if let Ok(event) = self
            .deps
            .event_log
            .append(
                self.agent_id,
                at,
                AgentEventKind::PermissionRequested { request_id: id },
            )
            .await
        {
            self.deps
                .bus
                .publish(AppEvent::AgentEventAppended { event });
        }
        apply_command(&self.deps, self.agent_id, AgentCommand::PermissionRequested).await?;
        let mode = load_agent(&self.deps, self.agent_id)
            .await?
            .permission_mode();
        if let Some(option_id) = policy_auto_option(mode, &prompt) {
            resolve_permission(&self.deps, &self.sessions, id, option_id, Answerer::Policy).await?;
        }
        Ok(id)
    }
}

fn policy_auto_option(mode: PermissionMode, prompt: &PermissionPrompt) -> Option<String> {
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

async fn apply_command(deps: &Deps, id: AgentId, command: AgentCommand) -> AppResult<Agent> {
    let mut agent = load_agent(deps, id).await?;
    agent.apply(command)?;
    save_agent(deps, agent).await
}
