//! Bottom-up summary refresh cached by git tree hash.

use super::MemoryService;
use crate::ports::SummaryRequest;
use crate::services::lookup::{load_project, not_found};
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{Chunk, ChunkSource, ModuleSummary, Project, ProjectId, SearchKind, SummaryView};

/// Folder summaries stay within this many words.
const FOLDER_WORDS: u32 = 120;
/// Project overview summaries stay within this many words.
const OVERVIEW_WORDS: u32 = 200;
/// Nested folders deeper than this use code-map lines instead of a summary.
const MAX_DEPTH: usize = 3;
/// Summarize calls allowed in one [`MemoryService::refresh_summary`].
const MAX_CALLS: u32 = 30;

/// Shared counters for one refresh walk.
struct Walk {
    project: ProjectId,
    repo: std::path::PathBuf,
    calls: u32,
}

impl MemoryService {
    /// Builds or returns the cached summary of `path` (`""` is the project overview).
    ///
    /// A fresh cache hit skips the model. Missing or stale children are built first.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project or the folder tree is missing, or port /
    /// summarizer failures.
    pub async fn refresh_summary(&self, project: ProjectId, path: &str) -> AppResult<SummaryView> {
        let loaded = load_project(&self.deps, project).await?;
        let repo = primary_repo_path(&loaded)?;
        let mut walk = Walk {
            project,
            repo: repo.to_path_buf(),
            calls: 0,
        };
        self.build_summary(&mut walk, path, 0).await
    }

    async fn build_summary(
        &self,
        walk: &mut Walk,
        path: &str,
        depth: usize,
    ) -> AppResult<SummaryView> {
        let hash = self.current_hash(walk, path).await?;
        if let Some(view) = self.fresh_cached(walk.project, path, &hash).await? {
            return Ok(view);
        }
        let previous = self.memory.summaries.get(walk.project, path).await?;
        let input = self.summary_input(walk, path, depth).await?;
        let text = self.call_summarizer(walk, path, input).await?;
        let summary = ModuleSummary {
            project: walk.project,
            path: path.to_owned(),
            text,
            source_hash: hash,
            generated_at: self.deps.clock.now(),
        };
        self.store_summary(&summary, previous.as_ref()).await?;
        Ok(SummaryView {
            summary,
            stale: false,
        })
    }

    async fn summary_input(&self, walk: &mut Walk, path: &str, depth: usize) -> AppResult<String> {
        let children = self.child_folders(walk.project, path).await?;
        let mut built = Vec::new();
        for child in children {
            let text = self.child_text(walk, &child, depth).await?;
            built.push((child, text));
        }
        if path.is_empty() {
            self.overview_input(walk.project, &built).await
        } else {
            self.folder_input(walk.project, path, &built).await
        }
    }

    async fn child_text(&self, walk: &mut Walk, child: &str, depth: usize) -> AppResult<String> {
        if depth >= MAX_DEPTH || walk.calls.saturating_add(1) >= MAX_CALLS {
            return self.child_code_map_lines(walk.project, child).await;
        }
        if let Some(hash) = self.memory.files.tree_hash(&walk.repo, child).await?
            && let Some(view) = self.fresh_cached(walk.project, child, &hash).await?
        {
            return Ok(view.summary.text);
        }
        match Box::pin(self.build_summary(walk, child, depth + 1)).await {
            Ok(view) => Ok(view.summary.text),
            Err(err) => {
                tracing::debug!(path = child, error = %err, "child summary skipped");
                self.child_code_map_lines(walk.project, child).await
            }
        }
    }

    async fn call_summarizer(
        &self,
        walk: &mut Walk,
        path: &str,
        input: String,
    ) -> AppResult<String> {
        if walk.calls >= MAX_CALLS {
            return Err(AppError::Provider("summary call cap reached".into()));
        }
        walk.calls = walk.calls.saturating_add(1);
        let max_words = if path.is_empty() {
            OVERVIEW_WORDS
        } else {
            FOLDER_WORDS
        };
        self.memory
            .summarizer
            .summarize(SummaryRequest {
                project: walk.project,
                path: path.to_owned(),
                input,
                max_words,
            })
            .await
    }

    async fn current_hash(&self, walk: &Walk, path: &str) -> AppResult<String> {
        not_found(
            "module summary",
            path.to_owned(),
            self.memory.files.tree_hash(&walk.repo, path).await?,
        )
    }

    async fn fresh_cached(
        &self,
        project: ProjectId,
        path: &str,
        hash: &str,
    ) -> AppResult<Option<SummaryView>> {
        let Some(summary) = self.memory.summaries.get(project, path).await? else {
            return Ok(None);
        };
        if summary.source_hash == hash {
            Ok(Some(SummaryView {
                summary,
                stale: false,
            }))
        } else {
            Ok(None)
        }
    }

    async fn store_summary(
        &self,
        summary: &ModuleSummary,
        previous: Option<&ModuleSummary>,
    ) -> AppResult<()> {
        self.memory.summaries.save(summary).await?;
        if let Some(old) = previous
            && old.source_hash != summary.source_hash
        {
            self.memory
                .search
                .remove_chunks(summary.project, &[summary_key(&old.path, &old.source_hash)])
                .await?;
        }
        self.memory
            .search
            .upsert_chunks(summary.project, &[summary_chunk(summary)])
            .await?;
        self.deps.bus.publish(AppEvent::MemoryChanged {
            project: summary.project,
        });
        Ok(())
    }
}

fn primary_repo_path(project: &Project) -> AppResult<&std::path::Path> {
    project
        .primary_repo()
        .map(kas_domain::Repo::path)
        .ok_or(AppError::NotFound {
            entity: "module summary",
            id: project.id().to_string(),
        })
}

fn summary_key(path: &str, hash: &str) -> String {
    format!("sum:{path}@{hash}")
}

fn summary_chunk(summary: &ModuleSummary) -> Chunk {
    let title = if summary.path.is_empty() {
        "overview".to_owned()
    } else {
        summary.path.clone()
    };
    Chunk {
        key: summary_key(&summary.path, &summary.source_hash),
        kind: SearchKind::Summary,
        source: ChunkSource::Summary {
            path: summary.path.clone(),
        },
        path: if summary.path.is_empty() {
            None
        } else {
            Some(summary.path.clone())
        },
        title,
        text: summary.text.clone(),
    }
}
