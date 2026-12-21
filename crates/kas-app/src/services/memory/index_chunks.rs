//! Symbol chunk keys and search documents for the code-map index.

use kas_domain::{BlobHash, Chunk, ChunkSource, FileIndex, RepoId, SearchKind, Symbol};

pub(super) fn stamp_repo(file: &mut FileIndex, repo: RepoId) {
    file.repo = Some(repo);
    for symbol in &mut file.symbols {
        symbol.repo = Some(repo);
    }
}

pub(super) fn symbol_chunks(file: &FileIndex) -> Vec<Chunk> {
    file.symbols
        .iter()
        .filter_map(|symbol| symbol_chunk(&file.blob, symbol))
        .collect()
}

fn symbol_chunk(blob: &BlobHash, symbol: &Symbol) -> Option<Chunk> {
    let repo = symbol.repo?;
    Some(Chunk {
        key: symbol_key(repo, blob, &symbol.qualified),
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

pub(super) fn symbol_chunk_keys(file: &FileIndex) -> Vec<String> {
    let Some(repo) = file.repo else {
        return Vec::new();
    };
    file.symbols
        .iter()
        .map(|symbol| symbol_key(repo, &file.blob, &symbol.qualified))
        .collect()
}

pub(super) fn legacy_symbol_keys(file: &FileIndex) -> Vec<String> {
    file.symbols
        .iter()
        .map(|symbol| format!("sym:{}:{}", file.blob.as_str(), symbol.qualified))
        .collect()
}

fn symbol_key(repo: RepoId, blob: &BlobHash, qualified: &str) -> String {
    format!("sym:{repo}:{}:{qualified}", blob.as_str())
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
                    keys.extend(legacy_symbol_keys(file));
                    keys
                })
        })
        .collect()
}
