//! Event sink wiring: turn/permission/error/exit events from a live session into domain
//! commands, mailbox delivery and permission auto-resolution.

use super::permissions::{policy_auto_option, resolve_permission};
use super::read_guard::read_only_refusal;
use super::turn_time::{TurnClock, add_assignee_active_time};
use super::{load_agent, save_agent};
use crate::ports::{AgentSession, EventSink, PermissionPrompt};
use crate::{AppEvent, AppResult, Deps, MailboxService};
use kas_domain::{
    AccountUsage, Agent, AgentCommand, AgentEventKind, AgentId, AgentStatus, Answerer,
    PermissionRequest, PermissionRequestId, TokenUsage, ToolCallStatus, ToolKind,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(super) struct AgentEventSink {
    pub(super) agent_id: AgentId,
    pub(super) deps: Deps,
    pub(super) mailbox: Arc<MailboxService>,
    sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
    reports: Option<Arc<crate::ReportService>>,
    usage: Option<Arc<crate::UsageService>>,
    pub(super) context: Arc<Mutex<Option<Arc<crate::ContextService>>>>,
    turn: TurnClock,
}

impl AgentEventSink {
    pub(super) fn new(
        agent_id: AgentId,
        deps: Deps,
        mailbox: Arc<MailboxService>,
        sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
        reports: Option<Arc<crate::ReportService>>,
        usage: Option<Arc<crate::UsageService>>,
        context: Arc<Mutex<Option<Arc<crate::ContextService>>>>,
    ) -> Self {
        Self {
            agent_id,
            deps,
            mailbox,
            sessions,
            reports,
            usage,
            context,
            turn: TurnClock::new(),
        }
    }
}

#[async_trait::async_trait]
impl EventSink for AgentEventSink {
    async fn emit(&self, kind: AgentEventKind) {
        let at = self.deps.clock.now();
        self.turn.note_event(at);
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
                if let Some(active) = self.turn.finish(at) {
                    add_assignee_active_time(&self.deps, self.agent_id, active).await;
                }
                if let Ok(agent) = load_agent(&self.deps, self.agent_id).await
                    && matches!(agent.status(), AgentStatus::WaitingLimit { .. })
                {
                    return;
                }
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
                let reason = message.clone();
                if apply_command(
                    &self.deps,
                    self.agent_id,
                    AgentCommand::Fail { reason: message },
                )
                .await
                .is_ok()
                {
                    self.note_agent_failed(reason, false).await;
                }
            }
            AgentEventKind::LimitHit { resets_at, .. } => {
                let Ok(agent) = load_agent(&self.deps, self.agent_id).await else {
                    return;
                };
                if !matches!(agent.status(), AgentStatus::Running) {
                    tracing::warn!(
                        agent_id = %self.agent_id,
                        status = ?agent.status(),
                        "dropping LimitHit while agent is not Running"
                    );
                    return;
                }
                let provider = agent.model().provider.clone();
                let _ = apply_command(
                    &self.deps,
                    self.agent_id,
                    AgentCommand::LimitHit {
                        provider,
                        resets_at,
                    },
                )
                .await;
            }
            AgentEventKind::Exited { exit_code } => {
                let reason = match exit_code {
                    Some(code) => format!("process exited with code {code}"),
                    None => "process exited".to_owned(),
                };
                let fail_reason = reason.clone();
                if apply_command(&self.deps, self.agent_id, AgentCommand::Fail { reason })
                    .await
                    .is_ok()
                {
                    self.note_agent_failed(fail_reason, true).await;
                }
            }
            AgentEventKind::Compacted => self.on_compacted().await,
            AgentEventKind::UserMessage { .. }
            | AgentEventKind::Started
            | AgentEventKind::AssistantText { .. }
            | AgentEventKind::Thought { .. }
            | AgentEventKind::ToolCall { .. }
            | AgentEventKind::ToolResult { .. }
            | AgentEventKind::Plan { .. } => {}
            AgentEventKind::Usage { usage } => {
                self.record_usage(usage, at).await;
            }
        }
    }

    async fn request_permission(
        &self,
        id: PermissionRequestId,
        prompt: PermissionPrompt,
    ) -> AppResult<()> {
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
        let agent = load_agent(&self.deps, self.agent_id).await?;
        if self.refuse_read_only_edit(&agent, id, &prompt).await? {
            return Ok(());
        }
        let mode = agent.permission_mode();
        if let Some(option_id) = policy_auto_option(mode, &prompt) {
            resolve_permission(&self.deps, &self.sessions, id, option_id, Answerer::Policy).await?;
        }
        Ok(())
    }

    async fn account_usage(&self, usage: AccountUsage) {
        let provider = usage.provider.clone();
        if let Err(err) = self.deps.account_usage.save(&usage).await {
            tracing::warn!(
                %err,
                provider = %provider,
                "could not store account usage snapshot"
            );
            return;
        }
        self.deps
            .bus
            .publish(AppEvent::AccountUsageChanged { provider });
    }
}

impl AgentEventSink {
    /// Rejects an edit inside a read-only snapshot in every mode; returns whether it did.
    async fn refuse_read_only_edit(
        &self,
        agent: &Agent,
        id: PermissionRequestId,
        prompt: &PermissionPrompt,
    ) -> AppResult<bool> {
        let Some(project) = self.deps.projects.get(agent.project_id()).await? else {
            return Ok(false);
        };
        let Some(refusal) = read_only_refusal(&project, agent, prompt) else {
            return Ok(false);
        };
        resolve_permission(
            &self.deps,
            &self.sessions,
            id,
            refusal.option_id,
            Answerer::Policy,
        )
        .await?;
        self.record_refusal(id, &refusal.message).await;
        Ok(true)
    }

    async fn record_refusal(&self, id: PermissionRequestId, message: &str) {
        let call_id = format!("refused-{id}");
        let kinds = [
            AgentEventKind::ToolCall {
                call_id: call_id.clone(),
                title: message.to_owned(),
                tool_kind: ToolKind::Edit,
            },
            AgentEventKind::ToolResult {
                call_id,
                status: ToolCallStatus::Failed,
                output: Some(message.to_owned()),
            },
        ];
        for kind in kinds {
            let at = self.deps.clock.now();
            if let Ok(event) = self.deps.event_log.append(self.agent_id, at, kind).await {
                self.deps
                    .bus
                    .publish(AppEvent::AgentEventAppended { event });
            }
        }
    }

    async fn record_usage(&self, tokens: TokenUsage, at: time::OffsetDateTime) {
        let Ok(mut agent) = load_agent(&self.deps, self.agent_id).await else {
            return;
        };
        agent.record_usage(tokens);
        if let Err(err) = save_agent(&self.deps, agent.clone()).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "could not store token usage");
            return;
        }
        let Some(ledger) = &self.usage else {
            return;
        };
        if let Err(err) = ledger.record(&agent, tokens, at).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "could not append usage ledger row");
        }
    }

    async fn note_agent_failed(&self, error: String, crashed: bool) {
        let Some(reports) = &self.reports else {
            return;
        };
        if let Err(err) = reports.agent_failed(self.agent_id, error, crashed).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "agent failure report failed");
        }
    }
}

async fn apply_command(deps: &Deps, id: AgentId, command: AgentCommand) -> AppResult<Agent> {
    let mut agent = load_agent(deps, id).await?;
    agent.apply(command)?;
    save_agent(deps, agent).await
}
