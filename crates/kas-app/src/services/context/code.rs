//! Modules and code map of a pack: only code that has to do with the task.

use super::ContextService;
use super::relevance::{self, Scored, TaskTerms};
use super::text::{pack_item, pack_section, pack_symbol_line, parent_folder, unique_folders};
use crate::{AppError, AppResult};
use kas_domain::{PackItem, PackSection, PackSectionKind, PackSource, Project, RepoId, Task};

/// Folders taken from task files or the best symbol matches.
const MAX_FOLDERS: usize = 3;
/// Token budget of the code-map section.
const CODE_MAP_TOKENS: u32 = 600;
/// A folder matching less than this share of the best one is left out.
const FOLDER_CUTOFF: f64 = 0.4;
/// Best matches that vote for the module folders.
const FOLDER_VOTES: usize = 40;

/// Folders to summarize and the code-map lines for one task.
pub(super) struct TaskCode {
    pub(super) folders: Vec<String>,
    pub(super) code_map: PackSection,
}

impl ContextService {
    /// Task files name the folders; without them the symbols that match the task do.
    pub(super) async fn task_code(
        &self,
        task: &Task,
        project: &Project,
        repo: Option<RepoId>,
    ) -> AppResult<TaskCode> {
        let named = unique_folders(
            task.spec()
                .files
                .iter()
                .map(|file| super::repos::task_folder(project, file)),
            MAX_FOLDERS,
        );
        let symbols = self.memory.indexed_symbols(task.project_id(), repo).await?;
        let area = self.role_area(task, project).await?;
        let terms = TaskTerms::of(task);
        // A large code map takes long enough to stall other requests, far more in a debug build.
        let mut ranked =
            tokio::task::spawn_blocking(move || relevance::rank(symbols, &terms, &area))
                .await
                .map_err(|err| AppError::Runtime(format!("ranking task context: {err}")))?;
        let folders = if named.is_empty() {
            ranked.retain(|item| item.score > 0.0);
            matched_folders(&ranked)
        } else {
            ranked.retain(|item| {
                named
                    .iter()
                    .any(|folder| relevance::under(&item.symbol.path, folder))
            });
            named
        };
        Ok(TaskCode {
            folders,
            code_map: pack_section(PackSectionKind::CodeMap, code_lines(project, &ranked)),
        })
    }

    /// Folders of the files that other tasks of the same role named.
    async fn role_area(&self, task: &Task, project: &Project) -> AppResult<Vec<String>> {
        let tasks = self.deps.tasks.list_by_project(task.project_id()).await?;
        let files = tasks
            .iter()
            .filter(|other| other.id() != task.id() && other.role() == task.role())
            .flat_map(|other| other.spec().files.iter())
            .map(|file| super::repos::task_folder(project, file));
        Ok(unique_folders(files, usize::MAX))
    }
}

/// Folders whose best matches add up to the most.
fn matched_folders(ranked: &[Scored]) -> Vec<String> {
    let mut totals: Vec<(String, f64)> = Vec::new();
    for item in ranked.iter().filter(|item| !item.filler).take(FOLDER_VOTES) {
        let folder = parent_folder(&item.symbol.path);
        if folder.is_empty() {
            continue;
        }
        match totals.iter_mut().find(|(seen, _)| *seen == folder) {
            Some((_, total)) => *total += item.score,
            None => totals.push((folder, item.score)),
        }
    }
    totals.sort_by(|left, right| right.1.total_cmp(&left.1));
    let floor = totals
        .first()
        .map_or(0.0, |(_, total)| total * FOLDER_CUTOFF);
    totals
        .into_iter()
        .filter(|(_, total)| *total >= floor)
        .take(MAX_FOLDERS)
        .map(|(folder, _)| folder)
        .collect()
}

fn code_lines(project: &Project, ranked: &[Scored]) -> Vec<PackItem> {
    let mut used = 0_u32;
    ranked
        .iter()
        .map(|item| {
            let symbol = &item.symbol;
            pack_item(
                pack_symbol_line(project, symbol),
                PackSource::Symbol {
                    path: symbol.path.clone(),
                    qualified: symbol.qualified.clone(),
                },
            )
        })
        .take_while(|item| {
            used = used.saturating_add(item.tokens);
            used <= CODE_MAP_TOKENS
        })
        .collect()
}
