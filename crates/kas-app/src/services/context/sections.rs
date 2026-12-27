//! Candidate pack sections assembled from the task, memory views and the mailbox.

use super::ContextService;
use super::budget_hint::BUDGET_LINE;
use super::safety::{safety_items, split_safety};
use super::secrets::ENV_LINE;
use super::text::{
    note_keyword_only, pack_item, pack_section, record_line, rule_item_text, sender_label,
    summary_pack_item, task_card,
};
use crate::services::RuleView;
use crate::services::memory::snippet;
use crate::{AppError, AppResult};
use kas_domain::{
    ChunkSource, MemoryQuery, MemoryRecordId, PackItem, PackSection, PackSectionKind, PackSource,
    SearchHit, SearchKind, Task,
};
use time::Duration;

/// Unread mailbox messages kept in the pack.
const MESSAGE_LIMIT: usize = 5;
/// Learnings older than this are left out of packs.
const LEARNING_MAX_AGE: Duration = Duration::days(30);
const RULES_NOTE: &str = "rules: not available yet";

/// Rule titles for the Rules section.
fn rules_section(views: &[RuleView]) -> PackSection {
    let items = views
        .iter()
        .map(|view| {
            pack_item(
                rule_item_text(view.record.title(), view.meta.scope()),
                PackSource::Record(view.record.id()),
            )
        })
        .collect();
    pack_section(PackSectionKind::Rules, items)
}

/// Sections plus notes collected while reading memory.
pub(super) struct Candidates {
    /// Candidate sections in any order; `fit_pack` reorders them.
    pub(super) sections: Vec<PackSection>,
    /// Assembly notes to append after budgeting.
    pub(super) notes: Vec<String>,
}

impl ContextService {
    /// Builds every candidate section for `task`. Search failures become notes.
    pub(in crate::services::context) async fn candidates(
        &self,
        task: &Task,
        budget: u32,
    ) -> AppResult<Candidates> {
        let mut notes = Vec::new();
        if self.rules.is_none() {
            notes.push(RULES_NOTE.to_owned());
        }
        let (project, repos) = self.task_repos(task).await?;
        let code = self.task_code(task, &project, repos.only()).await?;
        let (safety, rules) = split_safety(self.task_rules(task).await?);
        let safety = safety_items(&safety, task.id(), budget);
        let sections = vec![
            self.task_section(task, safety).await?,
            self.overview_section(task, &mut notes).await?,
            self.modules_section(task, &code.folders).await?,
            code.code_map,
            self.records_section(task, repos.only(), &mut notes).await?,
            rules_section(&rules),
            self.messages_section(task).await?,
            self.skills_section(task).await?,
        ];
        Ok(Candidates { sections, notes })
    }

    /// Active rules that match the task, most specific first.
    async fn task_rules(&self, task: &Task) -> AppResult<Vec<RuleView>> {
        let Some(rules) = self.rules.as_deref() else {
            return Ok(Vec::new());
        };
        let target = rules.target_for_task(task).await?;
        rules.for_target(task.project_id(), &target).await
    }

    /// The `.env` rule and the safety rules come first: a cut pack keeps its head.
    async fn task_section(&self, task: &Task, safety: Vec<PackItem>) -> AppResult<PackSection> {
        let source = PackSource::Task(task.id());
        let mut items = vec![pack_item(ENV_LINE.to_owned(), source.clone())];
        items.extend(safety);
        items.push(pack_item(task_card(task), source.clone()));
        items.push(pack_item(BUDGET_LINE.to_owned(), source.clone()));
        items.extend(self.plan_pack_items(task).await?);
        for line in self.secrets_hints(task).await? {
            items.push(pack_item(line, source.clone()));
        }
        Ok(pack_section(PackSectionKind::Task, items))
    }

    async fn modules_section(&self, task: &Task, folders: &[String]) -> AppResult<PackSection> {
        let mut items = Vec::new();
        for folder in folders {
            if let Some(item) = self.summary_item(task, folder).await? {
                items.push(item);
            }
        }
        Ok(pack_section(PackSectionKind::Modules, items))
    }

    pub(super) async fn summary_item(
        &self,
        task: &Task,
        path: &str,
    ) -> AppResult<Option<PackItem>> {
        match self.memory.module_summary(task.project_id(), path).await {
            Ok(view) => {
                if view.stale {
                    self.memory.request_summary(task.project_id(), path);
                }
                Ok(Some(summary_pack_item(view, path)))
            }
            Err(AppError::NotFound { .. }) => {
                self.memory.request_summary(task.project_id(), path);
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }

    async fn records_section(
        &self,
        task: &Task,
        repo: Option<kas_domain::RepoId>,
        notes: &mut Vec<String>,
    ) -> AppResult<PackSection> {
        let query = MemoryQuery {
            text: task.title().as_str().to_owned(),
            kinds: vec![
                SearchKind::Decision,
                SearchKind::Contract,
                SearchKind::KnownIssue,
                SearchKind::Fact,
                SearchKind::Learning,
            ],
            path: None,
            repo,
            limit: 10,
        };
        let Some(results) = self.search_or_note(task, query, "records", notes).await else {
            return Ok(pack_section(PackSectionKind::Records, Vec::new()));
        };
        note_keyword_only(results.mode, notes);
        let mut items = Vec::new();
        for hit in results.hits {
            if let Some(item) = self.record_item(task, &hit).await? {
                items.push(item);
            }
        }
        Ok(pack_section(PackSectionKind::Records, items))
    }

    async fn record_item(&self, task: &Task, hit: &SearchHit) -> AppResult<Option<PackItem>> {
        if hit.kind == SearchKind::Plan {
            return Ok(None);
        }
        let ChunkSource::Record(id) = hit.source else {
            return Ok(None);
        };
        if hit.kind == SearchKind::Learning && self.learning_is_stale(task, id).await? {
            return Ok(None);
        }
        Ok(Some(pack_item(
            record_line(hit.kind, &hit.title, &hit.snippet),
            PackSource::Record(id),
        )))
    }

    async fn learning_is_stale(&self, task: &Task, id: MemoryRecordId) -> AppResult<bool> {
        match self.memory.record(task.project_id(), id).await {
            Ok(record) => Ok(self.deps.clock.now() - record.created_at() > LEARNING_MAX_AGE),
            Err(AppError::NotFound { .. }) => Ok(true),
            Err(err) => Err(err),
        }
    }

    async fn messages_section(&self, task: &Task) -> AppResult<PackSection> {
        let Some(assignee) = task.assignee() else {
            return Ok(pack_section(PackSectionKind::Messages, Vec::new()));
        };
        let mut inbox = self.deps.messages.inbox(assignee, true).await?;
        let skip = inbox.len().saturating_sub(MESSAGE_LIMIT);
        inbox.drain(..skip);
        inbox.reverse();
        let items = inbox
            .into_iter()
            .map(|message| {
                let text = format!(
                    "from {}: {}",
                    sender_label(message.from()),
                    snippet(message.body())
                );
                pack_item(text, PackSource::Message(message.id()))
            })
            .collect();
        Ok(pack_section(PackSectionKind::Messages, items))
    }

    async fn search_or_note(
        &self,
        task: &Task,
        query: MemoryQuery,
        label: &str,
        notes: &mut Vec<String>,
    ) -> Option<kas_domain::SearchResults> {
        match self.memory.search(task.project_id(), query).await {
            Ok(results) => Some(results),
            Err(err) => {
                tracing::warn!(%err, section = label, "context pack search failed");
                notes.push(format!("{label}: search unavailable"));
                None
            }
        }
    }
}
