//! Read views: `code_map` slice within a token budget and `module_summary` with staleness.

use super::{MemoryService, lookup_project};
use crate::AppResult;
use crate::services::lookup::not_found;
use kas_domain::tokens;
use kas_domain::{CodeMapSlice, Project, ProjectId, RepoId, SummaryView, Symbol, parse_repo_path};

/// Default `code_map` token budget when the caller passes zero.
const DEFAULT_CODE_MAP_BUDGET: u32 = 1500;
/// Maximum symbols loaded before the token budget is applied.
const CODE_MAP_FETCH: usize = 500;

impl MemoryService {
    /// Ranked code-map signatures trimmed so the rendered lines stay within `budget_tokens`.
    ///
    /// A zero budget uses 1500. Symbols are taken in repo rank order; a later line is kept only
    /// while the running estimate of the kept lines stays within the budget.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project, or storage failures.
    pub async fn code_map(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
        path: Option<&str>,
        budget_tokens: u32,
    ) -> AppResult<CodeMapSlice> {
        lookup_project(&self.deps, project).await?;
        let budget = if budget_tokens == 0 {
            DEFAULT_CODE_MAP_BUDGET
        } else {
            budget_tokens
        };
        let symbols = self
            .memory
            .code_map
            .symbols(project, repo, path, CODE_MAP_FETCH)
            .await?;
        Ok(trim_code_map(path, symbols, budget))
    }

    /// Every indexed symbol of the project (or of one repo), highest rank first.
    pub(crate) async fn indexed_symbols(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
    ) -> AppResult<Vec<Symbol>> {
        self.memory
            .code_map
            .symbols(project, repo, None, usize::MAX)
            .await
    }

    /// Top-level folders that hold indexed code.
    pub(crate) async fn top_folders(&self, project: ProjectId) -> AppResult<Vec<String>> {
        let mut folders: Vec<String> = self
            .memory
            .code_map
            .files(project)
            .await?
            .iter()
            .filter(|file| !file.symbols.is_empty())
            .filter_map(|file| file.path.split_once('/'))
            .map(|(top, _)| top.to_owned())
            .collect();
        folders.sort();
        folders.dedup();
        Ok(folders)
    }

    /// Cached module summary plus whether the current tree hash still matches.
    ///
    /// `path` accepts a repo-relative folder or `name:path`. A plain path uses the primary repo.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for an unknown project or a missing summary
    /// (entity `"module summary"`), or port failures.
    pub async fn module_summary(&self, project: ProjectId, path: &str) -> AppResult<SummaryView> {
        let loaded = lookup_project(&self.deps, project).await?;
        let (repo, folder) =
            summary_target(&loaded, path).map_err(|_| crate::AppError::NotFound {
                entity: "module summary",
                id: path.to_owned(),
            })?;
        let summary = not_found(
            "module summary",
            path.to_owned(),
            self.memory.summaries.get(project, repo, &folder).await?,
        )?;
        let stale = match loaded.repos().iter().find(|item| item.id() == repo) {
            None => true,
            Some(item) => {
                let hash = self.memory.files.tree_hash(item.path(), &folder).await?;
                hash.as_deref() != Some(summary.source_hash.as_str())
            }
        };
        Ok(SummaryView { summary, stale })
    }
}

fn summary_target(project: &Project, path: &str) -> AppResult<(RepoId, String)> {
    let parsed = parse_repo_path(project, path).map_err(crate::AppError::Domain)?;
    Ok((parsed.repo, parsed.path))
}

fn trim_code_map(path: Option<&str>, symbols: Vec<Symbol>, budget: u32) -> CodeMapSlice {
    let mut kept = Vec::new();
    let mut tokens_used = 0_u32;
    let mut truncated = false;
    for symbol in symbols {
        let cost = tokens::estimate(&render_symbol(&symbol));
        if tokens_used.saturating_add(cost) > budget {
            truncated = true;
            break;
        }
        tokens_used = tokens_used.saturating_add(cost);
        kept.push(symbol);
    }
    CodeMapSlice {
        path: path.map(str::to_owned),
        symbols: kept,
        tokens: tokens_used,
        truncated,
    }
}

/// Renders one code-map symbol as `path:line kind signature`.
pub(crate) fn render_symbol(symbol: &Symbol) -> String {
    format!(
        "{}:{} {} {}",
        symbol.path,
        symbol.line_start,
        symbol.kind.label(),
        symbol.signature
    )
}
