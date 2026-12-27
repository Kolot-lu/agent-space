//! Prompt input for one folder or the project overview.

use super::MemoryService;
use super::Walk;
use super::reply::addresses_a_person;
use crate::AppResult;
use crate::services::memory::render_symbol;
use kas_domain::{CodeMapSlice, Symbol};
use std::collections::HashMap;

/// Token budget passed to `code_map` when collecting signatures.
const CODE_MAP_TOKENS: u32 = 1500;
/// Code-map lines kept on the project overview.
const OVERVIEW_LINES: usize = 40;
/// Code-map lines that stand in for a folder the call cap left out. There can be many of those.
const SKIPPED_LINES: usize = 5;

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

    /// Top-level folder summaries plus top code-map lines from each of those folders in turn.
    pub(super) async fn overview_input(
        &self,
        walk: &Walk,
        children: &[(String, String)],
    ) -> AppResult<String> {
        let mut lines: Vec<String> = children
            .iter()
            .map(|(child, text)| format!("{child}: {text}"))
            .collect();
        let symbols = self.indexed_symbols(walk.project, Some(walk.repo)).await?;
        for symbol in spread_by_folder(symbols, OVERVIEW_LINES) {
            lines.push(render_symbol(&symbol));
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

    /// The older summary of a folder the cap left out, else a few of its code-map lines.
    pub(super) async fn waiting_child_text(&self, walk: &Walk, child: &str) -> AppResult<String> {
        if let Some(text) = self.older_summary(walk, child).await? {
            return Ok(text);
        }
        let lines = self.child_code_map_lines(walk, child).await?;
        Ok(lines
            .lines()
            .take(SKIPPED_LINES)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// The stored summary of `path`, however old, unless it is a chat reply.
    pub(super) async fn older_summary(&self, walk: &Walk, path: &str) -> AppResult<Option<String>> {
        let stored = self
            .memory
            .summaries
            .get(walk.project, walk.repo, path)
            .await?;
        Ok(stored
            .map(|summary| summary.text)
            .filter(|text| !addresses_a_person(text)))
    }
}

/// Takes the best symbol of each top-level folder in turn, so one folder cannot fill the list.
fn spread_by_folder(symbols: Vec<Symbol>, max: usize) -> Vec<Symbol> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut placed: Vec<(usize, Symbol)> = symbols
        .into_iter()
        .map(|symbol| {
            // Files at the repository root share one turn.
            let top = symbol
                .path
                .split_once('/')
                .map_or("", |(top, _)| top)
                .to_owned();
            let turn = seen.entry(top).or_default();
            *turn += 1;
            (*turn, symbol)
        })
        .collect();
    placed.sort_by_key(|(turn, _)| *turn);
    placed
        .into_iter()
        .take(max)
        .map(|(_, symbol)| symbol)
        .collect()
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

/// Immediate child folders of `folder` inferred from indexed file paths.
pub(super) fn direct_children(folder: &str, files: &[String]) -> Vec<String> {
    let mut children = Vec::new();
    for file in files {
        if let Some(child) = child_of(folder, file)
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

#[cfg(test)]
mod tests {
    use super::spread_by_folder;
    use kas_domain::{Symbol, SymbolKind};

    fn symbol(path: &str) -> Symbol {
        Symbol {
            name: path.to_owned(),
            qualified: path.to_owned(),
            kind: SymbolKind::Function,
            path: path.to_owned(),
            repo: None,
            line_start: 1,
            line_end: 1,
            signature: String::new(),
            doc: None,
            body: String::new(),
            rank: 0.0,
        }
    }

    #[test]
    fn each_folder_gets_a_turn_and_root_files_share_one() {
        let ranked = ["app/a.ts", "app/b.ts", "x.rs", "y.rs", "crates/c.rs"];
        let picked: Vec<String> = spread_by_folder(ranked.map(symbol).to_vec(), 3)
            .into_iter()
            .map(|item| item.path)
            .collect();
        assert_eq!(picked, ["app/a.ts", "x.rs", "crates/c.rs"]);
    }
}
