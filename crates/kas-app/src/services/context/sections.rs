//! Candidate pack sections assembled from the task, memory views and the mailbox.

use super::ContextService;
use super::text::{pack_item, pack_section, record_line, sender_label, task_card, unique_folders};
use crate::services::memory::{render_symbol, snippet};
use crate::{AppError, AppResult};
use kas_domain::{
    ChunkSource, MemoryQuery, MemoryRecordId, PackItem, PackSection, PackSectionKind, PackSource,
    RuleScope, SearchHit, SearchKind, SearchMode, SummaryView, Task,
};
use time::Duration;

/// Folders taken from task files or the first symbol hits.
const MAX_FOLDERS: usize = 3;
/// Token budget passed to `code_map` for the first folder.
const CODE_MAP_TOKENS: u32 = 600;
/// Unread mailbox messages kept in the pack.
const MESSAGE_LIMIT: usize = 5;
/// Learnings older than this are left out of packs.
const LEARNING_MAX_AGE: Duration = Duration::days(30);
const RULES_NOTE: &str = "rules: not available yet";
const KEYWORD_ONLY_NOTE: &str = "keyword-only search";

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
    ) -> AppResult<Candidates> {
        let mut notes = Vec::new();
        if self.rules.is_none() {
            notes.push(RULES_NOTE.to_owned());
        }
        let folders = self.folders_for(task, &mut notes).await;
        let sections = vec![
            self.task_section(task).await?,
            self.overview_section(task).await?,
            self.modules_section(task, &folders).await?,
            self.code_map_section(task, folders.first().map(String::as_str))
                .await?,
            self.records_section(task, &mut notes).await?,
            self.rules_section(task).await?,
            self.messages_section(task).await?,
            self.skills_section(task).await?,
        ];
        Ok(Candidates { sections, notes })
    }

    async fn rules_section(&self, task: &Task) -> AppResult<PackSection> {
        let Some(rules) = self.rules.as_deref() else {
            return Ok(pack_section(PackSectionKind::Rules, Vec::new()));
        };
        let target = rules.target_for_task(task).await?;
        let views = rules.for_target(task.project_id(), &target).await?;
        let items = views
            .iter()
            .map(|view| {
                pack_item(
                    rule_item_text(view.record.title(), view.meta.scope()),
                    PackSource::Record(view.record.id()),
                )
            })
            .collect();
        Ok(pack_section(PackSectionKind::Rules, items))
    }

    async fn task_section(&self, task: &Task) -> AppResult<PackSection> {
        let mut items = vec![pack_item(task_card(task), PackSource::Task(task.id()))];
        items.extend(self.plan_pack_items(task).await?);
        if let Some(line) = self.secrets_hint(task).await? {
            items.push(pack_item(line, PackSource::Task(task.id())));
        }
        Ok(pack_section(PackSectionKind::Task, items))
    }

    async fn overview_section(&self, task: &Task) -> AppResult<PackSection> {
        let items = match self.summary_item(task, "").await? {
            Some(item) => vec![item],
            None => Vec::new(),
        };
        Ok(pack_section(PackSectionKind::Overview, items))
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

    async fn summary_item(&self, task: &Task, path: &str) -> AppResult<Option<PackItem>> {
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

    async fn code_map_section(&self, task: &Task, folder: Option<&str>) -> AppResult<PackSection> {
        let path = folder.filter(|value| !value.is_empty());
        let slice = self
            .memory
            .code_map(task.project_id(), path, CODE_MAP_TOKENS)
            .await?;
        let items = slice
            .symbols
            .iter()
            .map(|symbol| {
                pack_item(
                    render_symbol(symbol),
                    PackSource::Symbol {
                        path: symbol.path.clone(),
                        qualified: symbol.qualified.clone(),
                    },
                )
            })
            .collect();
        Ok(pack_section(PackSectionKind::CodeMap, items))
    }

    async fn records_section(
        &self,
        task: &Task,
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

    async fn folders_for(&self, task: &Task, notes: &mut Vec<String>) -> Vec<String> {
        if !task.spec().files.is_empty() {
            return unique_folders(task.spec().files.iter().cloned(), MAX_FOLDERS);
        }
        let query = MemoryQuery {
            text: task.title().as_str().to_owned(),
            kinds: vec![SearchKind::Symbol],
            path: None,
            limit: 10,
        };
        let Some(results) = self.search_or_note(task, query, "modules", notes).await else {
            return Vec::new();
        };
        note_keyword_only(results.mode, notes);
        unique_folders(results.hits.iter().filter_map(hit_path), MAX_FOLDERS)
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

fn summary_pack_item(view: SummaryView, path: &str) -> PackItem {
    let mut text = view.summary.text;
    if view.stale {
        text.push_str(" (stale)");
    }
    pack_item(
        text,
        PackSource::Summary {
            path: path.to_owned(),
        },
    )
}

fn hit_path(hit: &SearchHit) -> Option<String> {
    if let Some(path) = &hit.path {
        return Some(path.clone());
    }
    match &hit.source {
        ChunkSource::Symbol { path, .. } => Some(path.clone()),
        ChunkSource::Record(_) | ChunkSource::Summary { .. } | ChunkSource::Plan(_) => None,
    }
}

fn rule_item_text(title: &str, scope: &RuleScope) -> String {
    if matches!(scope, RuleScope::Project) {
        format!("- {title}")
    } else {
        format!("- {title} ({scope})")
    }
}

fn note_keyword_only(mode: SearchMode, notes: &mut Vec<String>) {
    if mode == SearchMode::KeywordOnly && !notes.iter().any(|note| note == KEYWORD_ONLY_NOTE) {
        notes.push(KEYWORD_ONLY_NOTE.to_owned());
    }
}
