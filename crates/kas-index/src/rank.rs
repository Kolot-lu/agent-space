//! `PageRank` over files, then a weighted split over each file's symbols.

use kas_domain::FileIndex;
use std::collections::{BTreeMap, BTreeSet};

const DAMPING: f64 = 0.85;
const MAX_ROUNDS: usize = 50;
const L1_EPS: f64 = 1e-6;

/// Ranks every symbol; ranks sum to 1.0 when any symbol exists.
#[must_use]
pub(crate) fn rank_symbols(files: &[FileIndex]) -> Vec<(String, String, f64)> {
    if files.is_empty() {
        return Vec::new();
    }
    let ordered = ordered_files(files);
    let file_ranks = pagerank(&ordered);
    let refs = reference_counts(&ordered);
    let mut ranked = split_ranks(&ordered, &file_ranks, &refs);
    ranked.sort_by(|left, right| {
        right
            .2
            .partial_cmp(&left.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
            .then_with(|| left.1.cmp(&right.1))
    });
    ranked
}

fn ordered_files(files: &[FileIndex]) -> Vec<&FileIndex> {
    let mut ordered: Vec<&FileIndex> = files.iter().collect();
    ordered.sort_by(|left, right| left.path.cmp(&right.path));
    ordered
}

fn pagerank(files: &[&FileIndex]) -> Vec<f64> {
    let n = files.len();
    let n_f = f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let (edges, out_weight) = file_graph(files);
    let mut rank = vec![1.0 / n_f; n];
    for _ in 0..MAX_ROUNDS {
        let next = iterate(&rank, &edges, &out_weight, n_f);
        let delta: f64 = rank.iter().zip(&next).map(|(a, b)| (a - b).abs()).sum();
        rank = next;
        if delta < L1_EPS {
            break;
        }
    }
    rank
}

fn iterate(rank: &[f64], edges: &[BTreeMap<usize, f64>], out_weight: &[f64], n_f: f64) -> Vec<f64> {
    let n = rank.len();
    let mut next = vec![(1.0 - DAMPING) / n_f; n];
    let mut dangling = 0.0;
    for (i, outgoing) in edges.iter().enumerate() {
        if out_weight[i] == 0.0 {
            dangling += rank[i];
            continue;
        }
        for (target, weight) in outgoing {
            next[*target] += DAMPING * rank[i] * weight / out_weight[i];
        }
    }
    let spread = DAMPING * dangling / n_f;
    for value in &mut next {
        *value += spread;
    }
    next
}

fn file_graph(files: &[&FileIndex]) -> (Vec<BTreeMap<usize, f64>>, Vec<f64>) {
    let definers = definers_by_name(files);
    let mut edges = vec![BTreeMap::new(); files.len()];
    let mut out_weight = vec![0.0; files.len()];
    for (from, file) in files.iter().enumerate() {
        for reference in &file.references {
            let Some(targets) = definers.get(reference) else {
                continue;
            };
            for &to in targets {
                if to == from {
                    continue;
                }
                *edges[from].entry(to).or_insert(0.0) += 1.0;
                out_weight[from] += 1.0;
            }
        }
    }
    (edges, out_weight)
}

fn definers_by_name(files: &[&FileIndex]) -> BTreeMap<String, Vec<usize>> {
    let mut map: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (index, file) in files.iter().enumerate() {
        for symbol in &file.symbols {
            map.entry(symbol.name.clone()).or_default().insert(index);
        }
    }
    map.into_iter()
        .map(|(name, set)| (name, set.into_iter().collect()))
        .collect()
}

fn reference_counts(files: &[&FileIndex]) -> BTreeMap<String, u32> {
    let mut counts = BTreeMap::new();
    for file in files {
        let unique: BTreeSet<&str> = file.references.iter().map(String::as_str).collect();
        for name in unique {
            *counts.entry(name.to_owned()).or_insert(0) += 1;
        }
    }
    counts
}

fn split_ranks(
    files: &[&FileIndex],
    file_ranks: &[f64],
    refs: &BTreeMap<String, u32>,
) -> Vec<(String, String, f64)> {
    let mut leftover = 0.0;
    let mut ranked = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if file.symbols.is_empty() {
            leftover += file_ranks[index];
            continue;
        }
        ranked.extend(split_file(file, file_ranks[index], refs));
    }
    if ranked.is_empty() {
        return ranked;
    }
    if leftover > 0.0 {
        let share = leftover / f64::from(u32::try_from(ranked.len()).unwrap_or(u32::MAX));
        for item in &mut ranked {
            item.2 += share;
        }
    }
    normalize(&mut ranked);
    ranked
}

fn split_file(
    file: &FileIndex,
    file_rank: f64,
    refs: &BTreeMap<String, u32>,
) -> Vec<(String, String, f64)> {
    let weights: Vec<f64> = file
        .symbols
        .iter()
        .map(|symbol| 1.0 + f64::from(*refs.get(&symbol.name).unwrap_or(&0)))
        .collect();
    let total: f64 = weights.iter().sum();
    file.symbols
        .iter()
        .zip(weights)
        .map(|(symbol, weight)| {
            (
                file.path.clone(),
                symbol.qualified.clone(),
                file_rank * weight / total,
            )
        })
        .collect()
}

fn normalize(ranked: &mut [(String, String, f64)]) {
    let sum: f64 = ranked.iter().map(|item| item.2).sum();
    if sum == 0.0 {
        return;
    }
    for item in ranked {
        item.2 /= sum;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::rank_symbols;
    use kas_domain::{BlobHash, FileIndex, Language, Symbol, SymbolKind};

    fn blob() -> BlobHash {
        BlobHash::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()
    }

    fn symbol(path: &str, name: &str) -> Symbol {
        Symbol {
            name: name.to_owned(),
            qualified: name.to_owned(),
            kind: SymbolKind::Function,
            path: path.to_owned(),
            repo: None,
            line_start: 1,
            line_end: 1,
            signature: name.to_owned(),
            doc: None,
            body: name.to_owned(),
            rank: 0.0,
        }
    }

    fn file(path: &str, names: &[&str], refs: &[&str]) -> FileIndex {
        FileIndex {
            path: path.to_owned(),
            repo: None,
            blob: blob(),
            language: Language::Rust,
            symbols: names.iter().map(|name| symbol(path, name)).collect(),
            references: refs.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    #[test]
    fn referenced_file_ranks_highest_and_sums_to_one() {
        let files = vec![
            file("a.rs", &["fa"], &["x"]),
            file("b.rs", &["fb"], &["x"]),
            file("c.rs", &["x"], &[]),
        ];
        let ranked = rank_symbols(&files);
        let sum: f64 = ranked.iter().map(|item| item.2).sum();
        assert!((sum - 1.0).abs() < 1e-9);
        let top = ranked.first().expect("ranked");
        assert_eq!(top.0, "c.rs");
        assert_eq!(top.1, "x");
    }

    #[test]
    fn shuffled_input_is_identical() {
        let a = file("a.rs", &["fa"], &["x"]);
        let b = file("b.rs", &["fb"], &["x"]);
        let c = file("c.rs", &["x"], &[]);
        let first = rank_symbols(&[a.clone(), b.clone(), c.clone()]);
        let second = rank_symbols(&[c, a, b]);
        assert_eq!(first, second);
    }
}
