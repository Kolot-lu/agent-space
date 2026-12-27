//! Bottom-up summary refresh cached by git tree hash.

use super::MemoryService;
use super::input::direct_children;
use super::reply::addresses_a_person;
use crate::ports::SummaryRequest;
use crate::services::lookup::{load_project, not_found};
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{
    Chunk, ChunkSource, ModuleSummary, Project, ProjectId, Repo, RepoId, SearchKind, SummaryView,
    parse_repo_path,
};
use std::path::PathBuf;

/// Folder summaries stay within this many words.
const FOLDER_WORDS: u32 = 120;
/// Project overview summaries stay within this many words.
const OVERVIEW_WORDS: u32 = 200;
/// Nested folders deeper than this use code-map lines instead of a summary.
const MAX_DEPTH: u32 = 3;
/// Summarize calls allowed in one [`MemoryService::refresh_summary`].
const MAX_CALLS: u32 = 30;
/// Ends the source hash of a summary written before every folder below it had one. Such a hash
/// matches no tree, so the summary reads as stale and the next refresh goes on from it.
const PARTIAL_MARK: &str = "+partial";

/// Shared counters for one refresh walk of a single repository.
pub(crate) struct Walk {
    pub(super) project: ProjectId,
    pub(super) repo: RepoId,
    root: PathBuf,
    /// Indexed file paths of the repository, read once for the whole walk.
    pub(super) files: Vec<String>,
    calls: u32,
}

impl MemoryService {
    /// Builds or returns the cached summary of `path` (`""` is the project overview).
    ///
    /// A fresh cache hit skips the model. Missing or stale children are built first, as far as
    /// the call cap allows; the view is stale when some had to wait for a later refresh.
    /// A plain path walks every repository; `name:path` walks that repository only.
    /// The returned view is the requested repository, or the primary repository.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project or the folder tree is missing, or port /
    /// summarizer failures.
    pub async fn refresh_summary(&self, project: ProjectId, path: &str) -> AppResult<SummaryView> {
        let loaded = load_project(&self.deps, project).await?;
        let (only, folder) = refresh_target(&loaded, path)?;
        let mut last = None;
        for repo in loaded.repos() {
            if only.is_some_and(|wanted| repo.id() != wanted) {
                continue;
            }
            let files = self.memory.code_map.file_blobs(project, repo.id()).await?;
            let mut walk = Walk {
                project,
                repo: repo.id(),
                root: repo.path().to_path_buf(),
                files: files.into_iter().map(|(path, _)| path).collect(),
                calls: 0,
            };
            let view = self.build_summary(&mut walk, &folder, 0).await?;
            let prefer =
                only == Some(repo.id()) || loaded.primary_repo().map(Repo::id) == Some(repo.id());
            if prefer || last.is_none() {
                last = Some(view);
            }
        }
        last.ok_or(AppError::NotFound {
            entity: "module summary",
            id: project.to_string(),
        })
    }

    async fn build_summary(
        &self,
        walk: &mut Walk,
        path: &str,
        depth: u32,
    ) -> AppResult<SummaryView> {
        let hash = self.current_hash(walk, path).await?;
        if let Some(view) = self.fresh_cached(walk, path, &hash).await? {
            return Ok(view);
        }
        let previous = self
            .memory
            .summaries
            .get(walk.project, walk.repo, path)
            .await?;
        let (input, complete) = self.summary_input(walk, path, depth).await?;
        let text = self.call_summarizer(walk, path, depth, input).await?;
        let summary = ModuleSummary {
            project: walk.project,
            repo: walk.repo,
            path: path.to_owned(),
            text,
            source_hash: if complete {
                hash
            } else {
                format!("{hash}{PARTIAL_MARK}")
            },
            generated_at: self.deps.clock.now(),
        };
        self.store_summary(&summary, previous.as_ref()).await?;
        Ok(SummaryView {
            summary,
            stale: !complete,
        })
    }

    /// Prompt input of `path`, and whether nothing below it had to wait.
    async fn summary_input(
        &self,
        walk: &mut Walk,
        path: &str,
        depth: u32,
    ) -> AppResult<(String, bool)> {
        let children = direct_children(path, &walk.files);
        let mut built = Vec::new();
        let mut complete = true;
        for child in children {
            let (text, whole) = self.child_text(walk, &child, depth).await?;
            complete &= whole;
            built.push((child, text));
        }
        let input = if path.is_empty() {
            self.overview_input(walk, &built).await?
        } else {
            self.folder_input(walk, path, &built).await?
        };
        Ok((input, complete))
    }

    /// What the parent reads about `child`, and `false` when a later refresh can tell more.
    async fn child_text(
        &self,
        walk: &mut Walk,
        child: &str,
        depth: u32,
    ) -> AppResult<(String, bool)> {
        if depth >= MAX_DEPTH {
            return Ok((self.child_code_map_lines(walk, child).await?, true));
        }
        if let Some(hash) = self.memory.files.tree_hash(&walk.root, child).await? {
            if let Some(view) = self.fresh_cached(walk, child, &hash).await? {
                return Ok((view.summary.text, true));
            }
            // This child needs a call, and so does each of the `depth + 1` folders open above it.
            if walk.calls.saturating_add(depth).saturating_add(1) >= MAX_CALLS {
                return Ok((self.waiting_child_text(walk, child).await?, false));
            }
        }
        match Box::pin(self.build_summary(walk, child, depth + 1)).await {
            Ok(view) => Ok((view.summary.text, !view.stale)),
            Err(err) => {
                tracing::debug!(path = child, error = %err, "child summary skipped");
                let text = match self.older_summary(walk, child).await? {
                    Some(text) => text,
                    None => self.child_code_map_lines(walk, child).await?,
                };
                Ok((text, true))
            }
        }
    }

    /// One summary, asked for a second time when the first answer talks to a person.
    async fn call_summarizer(
        &self,
        walk: &mut Walk,
        path: &str,
        depth: u32,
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
        let request = SummaryRequest {
            project: walk.project,
            repo: walk.repo,
            path: path.to_owned(),
            input,
            max_words,
        };
        let mut text = self.memory.summarizer.summarize(request.clone()).await?;
        // The second try must leave a call for each of the `depth` folders open above.
        if addresses_a_person(&text) && walk.calls.saturating_add(depth) < MAX_CALLS {
            walk.calls = walk.calls.saturating_add(1);
            text = self.memory.summarizer.summarize(request).await?;
        }
        if addresses_a_person(&text) {
            tracing::warn!(
                path,
                "summary not stored: it reads like a reply to a person"
            );
            return Err(AppError::Provider(
                "summary reads like a reply to a person".into(),
            ));
        }
        Ok(text)
    }

    async fn current_hash(&self, walk: &Walk, path: &str) -> AppResult<String> {
        not_found(
            "module summary",
            path.to_owned(),
            self.memory.files.tree_hash(&walk.root, path).await?,
        )
    }

    async fn fresh_cached(
        &self,
        walk: &Walk,
        path: &str,
        hash: &str,
    ) -> AppResult<Option<SummaryView>> {
        let Some(summary) = self
            .memory
            .summaries
            .get(walk.project, walk.repo, path)
            .await?
        else {
            return Ok(None);
        };
        // A chat reply stored before this check is rebuilt even though its tree is unchanged.
        if summary.source_hash == hash && !addresses_a_person(&summary.text) {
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
                .remove_chunks(
                    summary.project,
                    &[summary_key(old.repo, &old.path, &old.source_hash)],
                )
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

fn refresh_target(project: &Project, path: &str) -> AppResult<(Option<RepoId>, String)> {
    if let Some((prefix, _)) = path.split_once(':')
        && project.repo_by_name(prefix).is_some()
    {
        let parsed = parse_repo_path(project, path).map_err(AppError::Domain)?;
        return Ok((Some(parsed.repo), parsed.path));
    }
    Ok((None, path.to_owned()))
}

pub(super) fn summary_key(repo: RepoId, path: &str, hash: &str) -> String {
    format!("sum:{repo}:{path}@{hash}")
}

fn summary_chunk(summary: &ModuleSummary) -> Chunk {
    let title = if summary.path.is_empty() {
        "overview".to_owned()
    } else {
        summary.path.clone()
    };
    Chunk {
        key: summary_key(summary.repo, &summary.path, &summary.source_hash),
        kind: SearchKind::Summary,
        source: ChunkSource::Summary {
            path: summary.path.clone(),
        },
        path: if summary.path.is_empty() {
            None
        } else {
            Some(summary.path.clone())
        },
        repo: Some(summary.repo),
        title,
        text: summary.text.clone(),
    }
}
