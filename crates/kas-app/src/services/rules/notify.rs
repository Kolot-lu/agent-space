//! Mailbox messages for rule proposals: one targeted Question per agent proposal, one shared
//! note for imported ones, and the coordinator's decision added to a proposal's Question.

use super::RulesService;
use super::rule_issue_line;
use crate::AppResult;
use kas_domain::{
    AgentKind, MemoryRecordId, Message, MessageId, MessageKind, MessageTarget, ProjectId,
    Recipient, RecordStatus, RuleIssue, RuleSource, Sender,
};

/// Newest project messages searched for the shared import note or a proposal's Question.
const MESSAGE_LOOKBACK: usize = 500;
const IMPORT_NOTE_SUBJECT: &str = "Rule proposals";

impl RulesService {
    /// A Question that targets the rule, so Messages offers Approve / Reject on it.
    pub(super) async fn post_proposal_question(
        &self,
        project: ProjectId,
        by: Sender,
        id: MemoryRecordId,
        title: &str,
        issues: &[RuleIssue],
    ) -> AppResult<()> {
        let Some(recipient) = self.user_inbox_agent(project).await? else {
            return Ok(());
        };
        let mut body = format!("Approve or reject the proposed rule: {title}");
        for issue in issues {
            body.push('\n');
            body.push_str(&rule_issue_line(issue));
        }
        let message = Message::new(
            MessageId::from_uuid(self.deps.ids.next_uuid()),
            project,
            by,
            Recipient::Agent { id: recipient },
            MessageKind::Question,
            "Rule proposal".into(),
            body,
            None,
            self.deps.clock.now(),
        )?
        .with_target(Some(MessageTarget::Rule { id }));
        self.save_message(message).await
    }

    /// Upserts the one project note that counts imported proposals and opens Rules → Proposed.
    pub(super) async fn upsert_import_note(&self, project: ProjectId) -> AppResult<()> {
        let Some(recipient) = self.user_inbox_agent(project).await? else {
            return Ok(());
        };
        let waiting = self
            .views_for(project, &[RecordStatus::Proposed])
            .await?
            .iter()
            .filter(|view| view.meta.source() == RuleSource::Import)
            .count();
        let existing = self
            .find_message(project, |message| {
                message.target() == Some(MessageTarget::RuleProposals)
                    && matches!(message.from(), Sender::System)
            })
            .await?;
        let id = existing.map_or_else(
            || MessageId::from_uuid(self.deps.ids.next_uuid()),
            |message| message.id(),
        );
        let body = format!(
            "{waiting} imported rule proposals wait for review. Approve or reject them in \
             Rules → Proposed, or ask the coordinator to decide."
        );
        let message = Message::new(
            id,
            project,
            Sender::System,
            Recipient::Agent { id: recipient },
            MessageKind::Note,
            IMPORT_NOTE_SUBJECT.into(),
            body,
            None,
            self.deps.clock.now(),
        )?
        .with_target(Some(MessageTarget::RuleProposals));
        self.save_message(message).await
    }

    /// Adds `decision` (with the reason) to the Question of rule `id`, when there is one.
    pub(super) async fn note_decision(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        decision: &str,
    ) -> AppResult<()> {
        let Some(old) = self
            .find_message(project, |message| {
                message.target() == Some(MessageTarget::Rule { id })
            })
            .await?
        else {
            return Ok(());
        };
        let mut message = Message::new(
            old.id(),
            project,
            old.from().clone(),
            old.to().clone(),
            old.kind(),
            old.subject().to_owned(),
            format!("{}\n{decision}", old.body()),
            old.reply_to(),
            old.created_at(),
        )?
        .with_attachments(old.attachments().to_vec())
        .with_target(old.target());
        if let Some(at) = old.read_at() {
            message.mark_read(at);
        }
        self.save_message(message).await
    }

    async fn find_message(
        &self,
        project: ProjectId,
        wanted: impl Fn(&Message) -> bool,
    ) -> AppResult<Option<Message>> {
        Ok(self
            .deps
            .messages
            .list_by_project(project, MESSAGE_LOOKBACK)
            .await?
            .into_iter()
            .find(|message| wanted(message)))
    }

    async fn save_message(&self, message: Message) -> AppResult<()> {
        self.deps.messages.save(&message).await?;
        self.deps
            .bus
            .publish(crate::AppEvent::MessageSaved { message });
        Ok(())
    }

    async fn user_inbox_agent(&self, project: ProjectId) -> AppResult<Option<kas_domain::AgentId>> {
        let agents = self.deps.agents.list_by_project(project).await?;
        if let Some(coord) = agents
            .iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
        {
            return Ok(Some(coord.id()));
        }
        Ok(agents.first().map(kas_domain::Agent::id))
    }
}
