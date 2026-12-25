//! Symbol chunk keys and search documents for the code-map index.

use kas_domain::{Chunk, ChunkSource, FileIndex, RepoId, SearchKind, Symbol};
use std::collections::HashSet;

pub(super) fn stamp_repo(file: &mut FileIndex, repo: RepoId) {
    file.repo = Some(repo);
    for symbol in &mut file.symbols {
        symbol.repo = Some(repo);
    }
}

pub(super) fn symbol_chunks(file: &FileIndex) -> Vec<Chunk> {
    file.symbols
        .iter()
        .filter_map(|symbol| symbol_chunk(&file.path, symbol))
        .collect()
}

fn symbol_chunk(path: &str, symbol: &Symbol) -> Option<Chunk> {
    let repo = symbol.repo?;
    Some(Chunk {
        key: symbol_key(repo, path, &symbol.qualified),
        kind: SearchKind::Symbol,
        source: ChunkSource::Symbol {
            path: symbol.path.clone(),
            qualified: symbol.qualified.clone(),
        },
        path: Some(symbol.path.clone()),
        repo: Some(repo),
        title: symbol.qualified.clone(),
        text: symbol_text(symbol),
    })
}

fn symbol_text(symbol: &Symbol) -> String {
    let mut parts = vec![symbol.signature.as_str()];
    if let Some(doc) = symbol.doc.as_deref() {
        parts.push(doc);
    }
    parts.push(symbol.body.as_str());
    parts.join("\n")
}

/// Current keys: stable across edits, so an unchanged symbol keeps its vector.
pub(super) fn symbol_chunk_keys(file: &FileIndex) -> Vec<String> {
    let Some(repo) = file.repo else {
        return Vec::new();
    };
    file.symbols
        .iter()
        .map(|symbol| symbol_key(repo, &file.path, &symbol.qualified))
        .collect()
}

/// Every older key form of `file`'s symbols: per-blob keys and the pre-repo form.
pub(super) fn old_symbol_keys(file: &FileIndex) -> Vec<String> {
    file.symbols
        .iter()
        .flat_map(|symbol| old_keys(file, &symbol.qualified))
        .collect()
}

fn old_keys(file: &FileIndex, qualified: &str) -> Vec<String> {
    let legacy = format!("sym:{}:{qualified}", file.blob.as_str());
    match file.repo {
        Some(repo) => vec![
            format!("sym:{repo}:{}:{qualified}", file.blob.as_str()),
            legacy,
        ],
        None => vec![legacy],
    }
}

/// Old-form key → current key for symbols `current` shares with `previous`, so their chunks
/// and vectors move instead of being embedded again. Changed text is re-embedded by the upsert.
pub(super) fn migration_pairs(previous: &FileIndex, current: &FileIndex) -> Vec<(String, String)> {
    let Some(repo) = current.repo else {
        return Vec::new();
    };
    let known: HashSet<&str> = previous
        .symbols
        .iter()
        .map(|s| s.qualified.as_str())
        .collect();
    current
        .symbols
        .iter()
        .filter(|symbol| known.contains(symbol.qualified.as_str()))
        .flat_map(|symbol| {
            let to = symbol_key(repo, &current.path, &symbol.qualified);
            old_keys(previous, &symbol.qualified)
                .into_iter()
                .map(move |from| (from, to.clone()))
        })
        .collect()
}

/// Keys of `previous` that `current` no longer uses: all old forms, plus current-form keys of
/// symbols that disappeared.
pub(super) fn stale_keys(previous: &FileIndex, current: &FileIndex) -> Vec<String> {
    let wanted: HashSet<String> = symbol_chunk_keys(current).into_iter().collect();
    let mut stale = old_symbol_keys(previous);
    stale.extend(
        symbol_chunk_keys(previous)
            .into_iter()
            .filter(|key| !wanted.contains(key)),
    );
    stale
}

fn symbol_key(repo: RepoId, path: &str, qualified: &str) -> String {
    format!("sym:{repo}:{path}:{qualified}")
}

pub(super) fn chunk_keys_for_paths(
    known: &std::collections::HashMap<(RepoId, String), FileIndex>,
    repo: RepoId,
    paths: &[String],
) -> Vec<String> {
    paths
        .iter()
        .flat_map(|path| {
            known
                .get(&(repo, path.clone()))
                .map_or_else(Vec::new, |file| {
                    let mut keys = symbol_chunk_keys(file);
                    keys.extend(old_symbol_keys(file));
                    keys
                })
        })
        .collect()
}
