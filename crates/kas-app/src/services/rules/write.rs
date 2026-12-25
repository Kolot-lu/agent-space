//! Propose, user-add, approve, reject, retire and edit.

use super::RulesService;
use super::service::OPEN_PROPOSAL_CAP;
use super::types::{RuleInput, RuleView};
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{
    MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, RecordStatus, RuleMeta,
    RuleSource, Sender,
};

impl RulesService {
    /// Saves a Proposed rule. At most five open proposals per sender. An agent proposal posts a
    /// Question that targets the rule; imported ones share one note that opens Rules → Proposed.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the sender already has five open proposals,
    /// [`AppError::NotFound`] for an unknown project, [`AppError::Domain`] on invalid fields,
    /// or port failures.
    pub async fn propose(
        &self,
        project: ProjectId,
        by: Sender,
        source: RuleSource,
        input: RuleInput,
    ) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        self.ensure_proposal_room(project, &by).await?;
        let check_input = input.clone();
        let view = self
            .store_new(project, by.clone(), source, input, false)
            .await?;
        let issues = self
            .check(project, &check_input, Some(view.record.id()))
            .await?;
        if source == RuleSource::Import {
            self.upsert_import_note(project).await?;
        } else {
            self.post_proposal_question(
                project,
                by,
                view.record.id(),
                view.record.title(),
                &issues,
            )
            .await?;
        }
        self.publish(project);
        Ok(view)
    }

    /// Adds an Active rule as the user.
    ///
    /// # Errors
    /// Same as [`Self::propose`] without the proposal cap.
    pub async fn add_by_user(&self, project: ProjectId, input: RuleInput) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let check_input = input.clone();
        let view = self
            .store_new(project, Sender::User, RuleSource::User, input, true)
            .await?;
        self.check(project, &check_input, Some(view.record.id()))
            .await?;
        self.publish(project);
        Ok(view)
    }

    /// Activates a proposed rule. Optional `edit` replaces title, body, tags and scope first.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the rule is missing, [`AppError::Domain`] when it is
    /// not proposed or fields fail validation, or port failures.
    pub async fn approve(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        edit: Option<RuleInput>,
    ) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (mut record, mut meta) = self.load_rule(project, id).await?;
        if let Some(input) = edit {
            record = rewrite_fields(&record, &input)?;
            meta.set_scope(input.scope);
        }
        record.activate()?;
        self.persist_record(&record).await?;
        self.rules.save(&meta).await?;
        self.publish(project);
        Ok(RuleView { record, meta })
    }

    /// Retires a proposed rule (user reject).
    ///
    /// # Errors
    /// Same as [`Self::retire`].
    pub async fn reject(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        reason: Option<String>,
    ) -> AppResult<()> {
        let _ = reason;
        self.withdraw(project, id, RecordStatus::Proposed).await
    }

    /// Retires an active or proposed rule.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the rule is missing, [`AppError::Domain`] on an
    /// invalid transition, or port failures.
    pub async fn retire(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        reason: Option<String>,
    ) -> AppResult<()> {
        let _ = reason;
        load_project(&self.deps, project).await?;
        let (mut record, _) = self.load_rule(project, id).await?;
        record.retire()?;
        self.memory.records.save(&record).await?;
        self.publish(project);
        Ok(())
    }

    /// Supersedes an active rule. The successor stays Active and copies metadata.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the rule is not active, plus the usual load and
    /// domain errors.
    pub async fn edit(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        input: RuleInput,
    ) -> AppResult<RuleView> {
        load_project(&self.deps, project).await?;
        let (mut old, meta) = self.load_rule(project, id).await?;
        if old.status() != RecordStatus::Active {
            return Err(AppError::Validation(
                "only an active rule can be edited".into(),
            ));
        }
        let successor = new_rule_record(
            &self.deps,
            project,
            old.author().clone(),
            &input,
            true,
            Some(old.id()),
        )?;
        self.persist_record(&successor).await?;
        old.mark_superseded(successor.id())?;
        self.memory.records.save(&old).await?;
        let copied = copy_meta(&meta, successor.id(), input.scope)?;
        self.rules.save(&copied).await?;
        self.publish(project);
        Ok(RuleView {
            record: successor,
            meta: copied,
        })
    }

    pub(super) async fn store_new(
        &self,
        project: ProjectId,
        author: Sender,
        source: RuleSource,
        input: RuleInput,
        activate: bool,
    ) -> AppResult<RuleView> {
        let record = new_rule_record(&self.deps, project, author.clone(), &input, activate, None)?;
        self.persist_record(&record).await?;
        let meta = RuleMeta::new(
            record.id(),
            input.scope,
            source,
            input.reason,
            author,
            Vec::new(),
        )?;
        self.rules.save(&meta).await?;
        Ok(RuleView { record, meta })
    }

    async fn ensure_proposal_room(&self, project: ProjectId, by: &Sender) -> AppResult<()> {
        if matches!(by, Sender::System) {
            return Ok(());
        }
        let open = self
            .views_for(project, &[RecordStatus::Proposed])
            .await?
            .into_iter()
            .filter(|view| view.meta.proposed_by() == by)
            .count();
        if open >= OPEN_PROPOSAL_CAP {
            Err(AppError::Validation(
                "at most 5 open rule proposals per proposer".into(),
            ))
        } else {
            Ok(())
        }
    }

    async fn withdraw(
        &self,
        project: ProjectId,
        id: MemoryRecordId,
        expected: RecordStatus,
    ) -> AppResult<()> {
        load_project(&self.deps, project).await?;
        let (record, _) = self.load_rule(project, id).await?;
        if record.status() != expected {
            return Err(AppError::Validation(
                "only a proposed rule can be rejected".into(),
            ));
        }
        self.retire(project, id, None).await
    }
}

pub(super) fn new_rule_record(
    deps: &crate::Deps,
    project: ProjectId,
    author: Sender,
    input: &RuleInput,
    activate: bool,
    supersedes: Option<MemoryRecordId>,
) -> AppResult<MemoryRecord> {
    let mut record = MemoryRecord::new(
        MemoryRecordId::from_uuid(deps.ids.next_uuid()),
        project,
        author,
        NewRecord {
            kind: MemoryKind::Rule,
            title: input.title.clone(),
            body: input.body.clone(),
            tags: input.tags.clone(),
            links: Vec::new(),
        },
        deps.clock.now(),
    )?;
    if activate {
        record.activate()?;
    }
    if let Some(previous) = supersedes {
        record = restore_supersedes(&record, previous)?;
    }
    Ok(record)
}

fn restore_supersedes(record: &MemoryRecord, previous: MemoryRecordId) -> AppResult<MemoryRecord> {
    Ok(MemoryRecord::restore(
        record.id(),
        record.project(),
        record.kind(),
        record.title().to_owned(),
        record.body().to_owned(),
        record.tags().to_vec(),
        record.links().to_vec(),
        record.status(),
        record.author().clone(),
        record.created_at(),
        Some(previous),
        record.superseded_by(),
    )?)
}

pub(super) fn rewrite_fields(record: &MemoryRecord, input: &RuleInput) -> AppResult<MemoryRecord> {
    Ok(MemoryRecord::restore(
        record.id(),
        record.project(),
        record.kind(),
        input.title.clone(),
        input.body.clone(),
        input.tags.clone(),
        record.links().to_vec(),
        record.status(),
        record.author().clone(),
        record.created_at(),
        record.supersedes(),
        record.superseded_by(),
    )?)
}

fn copy_meta(
    meta: &RuleMeta,
    record: MemoryRecordId,
    scope: kas_domain::RuleScope,
) -> Result<RuleMeta, kas_domain::DomainError> {
    RuleMeta::restore(
        record,
        scope,
        meta.source(),
        meta.reason().map(str::to_owned),
        meta.proposed_by().clone(),
        meta.enforced_by().to_vec(),
        meta.last_confirmed_at(),
        meta.last_matched_at(),
    )
}
