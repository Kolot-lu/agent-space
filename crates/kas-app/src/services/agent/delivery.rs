//! Event sink wiring: turn/permission/error/exit events from a live session into domain
//! commands, mailbox delivery and permission auto-resolution.

use super::chunk_burst::{ChunkBurst, is_chunk};
use super::load_agent;
use super::permissions::{cancel_request, close_pending, policy_auto_option, resolve_permission};
use super::read_guard::read_only_refusal;
use super::turn_time::{TurnClock, add_assignee_active_time};
use super::update::update_agent;
use crate::ports::{AgentSession, EventSink, PermissionPrompt};
use crate::{AppEvent, AppResult, Deps, MailboxService};
use kas_domain::{
    AccountUsage, Agent, AgentCommand, AgentEventKind, AgentId, AgentStatus, Answerer,
    ContextUsage, PermissionRequest, PermissionRequestId, StopReason, TokenUsage, ToolCallStatus,
    ToolKind,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

pub(super) struct AgentEventSink {
    pub(super) agent_id: AgentId,
    pub(super) deps: Deps,
    pub(super) mailbox: Arc<MailboxService>,
    /// Weak: the sessions map owns the session that owns this sink, so a strong handle would
    /// keep every live session alive after the service is dropped.
    pub(super) sessions: Weak<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
    pub(super) reports: Option<Arc<crate::ReportService>>,
    pub(super) usage: Option<Arc<crate::UsageService>>,
    pub(super) context: Arc<Mutex<Option<Arc<crate::ContextService>>>>,
    pub(super) questions: Arc<Mutex<Option<Weak<crate::QuestionService>>>>,
    pub(super) liveness: Arc<super::liveness::Liveness>,
    pub(super) turn: TurnClock,
    pub(super) chunks: Arc<ChunkBurst>,
}

#[async_trait::async_trait]
impl EventSink for AgentEventSink {
    async fn emit(&self, kind: AgentEventKind) {
        let at = self.deps.clock.now();
        self.turn.note_event(at);
        if let AgentEventKind::ContextUsage {
            used_tokens,
            window_tokens,
        } = kind
        {
            // A snapshot for the composer meter: kept on the agent, not in the timeline.
            return self.record_context(used_tokens, window_tokens).await;
        }
        if is_chunk(&kind) {
            return self.chunks.push(kind, at).await;
        }
        // Streamed text that waits goes first: the timeline keeps its order.
        self.chunks.flush().await;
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
            AgentEventKind::TurnFinished { stop_reason } => {
                let cancelled = matches!(stop_reason, StopReason::Cancelled);
                if let Some(active) = self.turn.finish(at) {
                    add_assignee_active_time(&self.deps, self.agent_id, active).await;
                }
                self.end_turn(cancelled).await;
                if !cancelled {
                    self.after_coordinator_turn();
                }
                // Input that waits for the end of this turn goes on now.
                self.liveness.turn_ended(self.agent_id);
            }
            AgentEventKind::PermissionRequested { .. } => {
                let _ = self.apply_command(AgentCommand::PermissionRequested).await;
            }
            AgentEventKind::Error { message } => {
                let reason = message.clone();
                if self
                    .apply_command(AgentCommand::Fail { reason: message })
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
                let _ = self
                    .apply_command(AgentCommand::LimitHit {
                        provider,
                        resets_at,
                    })
                    .await;
            }
            AgentEventKind::Exited { exit_code } => self.on_exited(exit_code).await,
            AgentEventKind::Compacted => self.on_compacted().await,
            AgentEventKind::SessionClosed { .. }
            | AgentEventKind::SessionResumed { .. }
            | AgentEventKind::UserMessage { .. }
            | AgentEventKind::Started
            | AgentEventKind::AssistantText { .. }
            | AgentEventKind::Thought { .. }
            | AgentEventKind::ToolCall { .. }
            | AgentEventKind::ToolResult { .. }
            | AgentEventKind::Plan { .. }
            | AgentEventKind::ContextUsage { .. } => {}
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
        // A request outside a turn (the agent was just stopped) is turned down unrecorded.
        let mut asking = load_agent(&self.deps, self.agent_id).await?;
        asking.apply(AgentCommand::PermissionRequested)?;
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
        self.chunks.flush().await;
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
        if let Err(err) = self.apply_command(AgentCommand::PermissionRequested).await {
            // Stopped in between: nobody will answer.
            cancel_request(&self.deps, request).await?;
            return Err(err);
        }
        let agent = load_agent(&self.deps, self.agent_id).await?;
        if self.refuse_read_only_edit(&agent, id, &prompt).await? {
            return Ok(());
        }
        let mode = agent.permission_mode();
        if let Some(option_id) = policy_auto_option(mode, &prompt) {
            let Some(sessions) = self.sessions.upgrade() else {
                return Ok(());
            };
            resolve_permission(&self.deps, &sessions, id, option_id, Answerer::Policy).await?;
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
    async fn end_turn(&self, cancelled: bool) {
        // The end of a turn a pause cancelled: whatever runs by now is another.
        if self.liveness.cancelled_turn_ended(self.agent_id) {
            return;
        }
        if let Ok(agent) = load_agent(&self.deps, self.agent_id).await
            && matches!(agent.status(), AgentStatus::WaitingLimit { .. })
        {
            return;
        }
        // Nobody reads an answer to what the ended turn still asks.
        if let Err(err) = close_pending(&self.deps, &[self.agent_id]).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "closing permission requests failed");
        }
        if let Err(err) = self.apply_command(AgentCommand::TurnFinished).await {
            tracing::debug!(agent_id = %self.agent_id, %err, "turn end left the status as it is");
        }
        // Detached: delivery may itself prompt this agent's session, which is this
        // live-session task's own caller for `TurnFinished` — awaiting it inline here
        // would self-deadlock-guard against that re-entrant prompt. Errors are logged,
        // not fatal, and never block the event stream.
        let mailbox = Arc::clone(&self.mailbox);
        let agent_id = self.agent_id;
        tokio::spawn(async move {
            if let Err(err) = mailbox.after_turn(agent_id, cancelled).await {
                tracing::warn!(%agent_id, %err, "mailbox delivery after turn finished failed");
            }
        });
    }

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
        let Some(sessions) = self.sessions.upgrade() else {
            return Ok(false);
        };
        resolve_permission(
            &self.deps,
            &sessions,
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
                description: None,
                added: None,
                removed: None,
            },
            AgentEventKind::ToolResult {
                call_id,
                status: ToolCallStatus::Failed,
                output: Some(message.to_owned()),
            },
        ];
        self.chunks.flush().await;
        for kind in kinds {
            let at = self.deps.clock.now();
            if let Ok(event) = self.deps.event_log.append(self.agent_id, at, kind).await {
                self.deps
                    .bus
                    .publish(AppEvent::AgentEventAppended { event });
            }
        }
    }

    async fn on_exited(&self, exit_code: Option<i32>) {
        // A session the daemon closed on purpose exits as expected.
        if let Ok(agent) = load_agent(&self.deps, self.agent_id).await
            && matches!(agent.status(), AgentStatus::Asleep | AgentStatus::Stopped)
        {
            return;
        }
        let reason = match exit_code {
            Some(code) => format!("process exited with code {code}"),
            None => "process exited".to_owned(),
        };
        let fail_reason = reason.clone();
        if self
            .apply_command(AgentCommand::Fail { reason })
            .await
            .is_ok()
        {
            self.note_agent_failed(fail_reason, true).await;
        }
    }

    async fn record_context(&self, used_tokens: u64, window_tokens: u64) {
        let usage = ContextUsage {
            used_tokens,
            window_tokens,
        };
        // Most updates repeat the last one.
        if let Ok(agent) = load_agent(&self.deps, self.agent_id).await
            && agent.context_usage() == Some(usage)
        {
            return;
        }
        let stored = update_agent(&self.deps, self.agent_id, move |agent| {
            agent.set_context_usage(usage);
            Ok(())
        });
        if let Err(err) = stored.await {
            tracing::warn!(agent_id = %self.agent_id, %err, "could not store context usage");
        }
    }

    async fn record_usage(&self, tokens: TokenUsage, at: time::OffsetDateTime) {
        let stored = update_agent(&self.deps, self.agent_id, move |agent| {
            agent.record_usage(tokens);
            Ok(())
        });
        let agent = match stored.await {
            Ok(agent) => agent,
            Err(err) => {
                tracing::warn!(agent_id = %self.agent_id, %err, "could not store token usage");
                return;
            }
        };
        let Some(ledger) = &self.usage else {
            return;
        };
        if let Err(err) = ledger.record(&agent, tokens, at).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "could not append usage ledger row");
        }
    }

    async fn note_agent_failed(&self, error: String, crashed: bool) {
        if let Err(err) = close_pending(&self.deps, &[self.agent_id]).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "closing permission requests failed");
        }
        let Some(reports) = &self.reports else {
            return;
        };
        if let Err(err) = reports.agent_failed(self.agent_id, error, crashed).await {
            tracing::warn!(agent_id = %self.agent_id, %err, "agent failure report failed");
        }
    }

    async fn apply_command(&self, command: AgentCommand) -> AppResult<Agent> {
        let change = move |agent: &mut Agent| agent.apply(command);
        let saved = update_agent(&self.deps, self.agent_id, change).await?;
        self.liveness.observe(&saved, self.deps.clock.now());
        Ok(saved)
    }
}
