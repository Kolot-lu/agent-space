//! Path overlap matching for concurrent tasks.

use std::collections::BTreeSet;

/// Returns the sorted unique paths from `a` or `b` that overlap the other list.
///
/// Two entries match when they are equal, or when one is a declared directory
/// (ends with `/`) and is a prefix of the other. Paths are normalised first:
/// `\` becomes `/` and a leading `./` is stripped.
#[must_use]
pub fn overlapping_paths(a: &[String], b: &[String]) -> Vec<String> {
    let left = normalised(a);
    let right = normalised(b);
    let mut matched = BTreeSet::new();
    for path in &left {
        if right.iter().any(|other| paths_match(path, other)) {
            matched.insert(path.clone());
        }
    }
    for path in &right {
        if left.iter().any(|other| paths_match(path, other)) {
            matched.insert(path.clone());
        }
    }
    matched.into_iter().collect()
}

fn normalised(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = paths
        .iter()
        .map(|path| normalise_path(path))
        .filter(|path| !path.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

fn normalise_path(path: &str) -> String {
    let mut text = path.replace('\\', "/");
    while let Some(rest) = text.strip_prefix("./") {
        text = rest.to_owned();
    }
    text
}

fn paths_match(left: &str, right: &str) -> bool {
    left == right || directory_prefix(left, right) || directory_prefix(right, left)
}

fn directory_prefix(directory: &str, path: &str) -> bool {
    directory.ends_with('/') && path.starts_with(directory)
}

#[cfg(test)]
mod tests {
    use super::overlapping_paths;

    fn paths(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn equal_paths_match() {
        assert_eq!(
            overlapping_paths(&paths(&["crates/a.rs"]), &paths(&["crates/a.rs"])),
            paths(&["crates/a.rs"])
        );
    }

    #[test]
    fn directory_prefix_matches_child() {
        assert_eq!(
            overlapping_paths(&paths(&["crates/a/"]), &paths(&["crates/a/lib.rs"])),
            paths(&["crates/a/", "crates/a/lib.rs"])
        );
    }

    #[test]
    fn directory_prefix_does_not_match_sibling_name() {
        assert_eq!(
            overlapping_paths(&paths(&["crates/a/"]), &paths(&["crates/ab.rs"])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn normalises_dot_slash_and_backslashes() {
        assert_eq!(
            overlapping_paths(&paths(&["./crates\\a.rs"]), &paths(&["crates/a.rs"]),),
            paths(&["crates/a.rs"])
        );
    }

    #[test]
    fn file_without_slash_is_not_a_directory_prefix() {
        assert_eq!(
            overlapping_paths(&paths(&["crates/a"]), &paths(&["crates/a/lib.rs"])),
            Vec::<String>::new()
        );
    }
}
