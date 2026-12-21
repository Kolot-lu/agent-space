//! Prompt input for one folder or the project overview.

use super::MemoryService;
use super::Walk;
use crate::AppResult;
use crate::services::memory::render_symbol;
use kas_domain::{CodeMapSlice, FileIndex};

/// Token budget passed to `code_map` when collecting signatures.
const CODE_MAP_TOKENS: u32 = 1500;
/// Code-map lines kept on the project overview.
const OVERVIEW_LINES: usize = 40;

impl MemoryService {
    /// Direct-file signatures of `path` plus already-built child summary texts.
    pub(super) async fn folder_input(
        &self,
        walk: &Walk,
        path: &str,
        children: &[(String, String)],
    ) -> AppResult<String> {
        let mut lines = self.direct_signatures(walk, path).await?;
        for (child, text) in children {
            lines.push(format!("{child}: {text}"));
        }
        Ok(lines.join("\n"))
    }

    /// Top-level folder summaries plus the top overview code-map lines.
    pub(super) async fn overview_input(
        &self,
        walk: &Walk,
        children: &[(String, String)],
    ) -> AppResult<String> {
        let mut lines: Vec<String> = children
            .iter()
            .map(|(child, text)| format!("{child}: {text}"))
            .collect();
        let slice = self
            .code_map(walk.project, Some(walk.repo), None, CODE_MAP_TOKENS)
            .await?;
        for symbol in slice.symbols.iter().take(OVERVIEW_LINES) {
            lines.push(render_symbol(symbol));
        }
        Ok(lines.join("\n"))
    }

    /// Signatures of files that sit directly in `path`, not in a nested folder.
    pub(super) async fn direct_signatures(
        &self,
        walk: &Walk,
        path: &str,
    ) -> AppResult<Vec<String>> {
        let slice = self.path_slice(walk, path).await?;
        Ok(slice
            .symbols
            .iter()
            .filter(|symbol| file_in_folder(&symbol.path, path))
            .map(render_symbol)
            .collect())
    }

    /// Ranked code-map lines under `path`, used when a child summary is skipped.
    pub(super) async fn child_code_map_lines(&self, walk: &Walk, path: &str) -> AppResult<String> {
        let slice = self.path_slice(walk, path).await?;
        Ok(slice
            .symbols
            .iter()
            .map(render_symbol)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Code-map slice for `path`, or the whole repository when `path` is empty.
    async fn path_slice(&self, walk: &Walk, path: &str) -> AppResult<CodeMapSlice> {
        let prefix = (!path.is_empty()).then_some(path);
        self.code_map(walk.project, Some(walk.repo), prefix, CODE_MAP_TOKENS)
            .await
    }

    /// Immediate child folders of `path` inferred from indexed file paths of this repo.
    pub(super) async fn child_folders(&self, walk: &Walk, path: &str) -> AppResult<Vec<String>> {
        let files = self.memory.code_map.files(walk.project).await?;
        let mine: Vec<FileIndex> = files
            .into_iter()
            .filter(|file| file.repo == Some(walk.repo))
            .collect();
        Ok(direct_children(path, &mine))
    }
}

fn file_in_folder(file: &str, folder: &str) -> bool {
    match folder {
        "" => !file.contains('/'),
        prefix => file
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| !rest.contains('/')),
    }
}

fn direct_children(folder: &str, files: &[FileIndex]) -> Vec<String> {
    let mut children = Vec::new();
    for file in files {
        if let Some(child) = child_of(folder, &file.path)
            && !children.iter().any(|seen| seen == &child)
        {
            children.push(child);
        }
    }
    children.sort();
    children
}

fn child_of(folder: &str, file: &str) -> Option<String> {
    let rest = if folder.is_empty() {
        file
    } else {
        file.strip_prefix(folder)?.strip_prefix('/')?
    };
    let (name, _) = rest.split_once('/')?;
    if name.is_empty() {
        return None;
    }
    if folder.is_empty() {
        Some(name.to_owned())
    } else {
        Some(format!("{folder}/{name}"))
    }
}
