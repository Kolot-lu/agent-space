//! Key names that several repos offer for import. Each repo keeps its own value.

use kas_domain::{RepoFindings, RepoId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const MAX_KEYS: usize = 10;

/// One note line naming the keys offered by two or more repos and those repos, or `None`.
pub(super) fn shared_keys_line(
    findings: &[(RepoId, RepoFindings)],
    label: impl Fn(RepoId) -> String,
) -> Option<String> {
    let mut repos_by_key: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (repo, found) in findings {
        for file in found.env_files.iter().filter(|file| file.offered) {
            for key in &file.keys {
                repos_by_key
                    .entry(key.as_str())
                    .or_default()
                    .insert(label(*repo));
            }
        }
    }
    let shared: Vec<String> = repos_by_key
        .into_iter()
        .filter(|(_, repos)| repos.len() > 1)
        .map(|(key, repos)| {
            let names: Vec<String> = repos.into_iter().collect();
            format!("{key} ({})", names.join(", "))
        })
        .collect();
    if shared.is_empty() {
        return None;
    }
    let mut line = format!(
        "keys in several repos (each repo keeps its own value; a command gets the value of the repo it runs in): {}",
        shared
            .iter()
            .take(MAX_KEYS)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    );
    if shared.len() > MAX_KEYS {
        let _ = write!(line, " and {} more", shared.len() - MAX_KEYS);
    }
    Some(line)
}
