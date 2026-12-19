//! Merge commit messages and coordinator / approve note text.

pub(super) fn merge_message(title: &str, branch: &str) -> String {
    format!("{title}\n\nMerged from {branch}.")
}

pub(super) fn approve_note(title: &str, target: Option<&str>, commit: Option<&str>) -> String {
    match (target, commit) {
        (Some(target), Some(commit)) => {
            let short = short_sha(commit);
            format!("{title}: approved and merged into {target} ({short}).")
        }
        _ => format!("{title}: approved."),
    }
}

pub(super) fn short_sha(commit: &str) -> &str {
    let end = commit
        .char_indices()
        .nth(7)
        .map_or(commit.len(), |(i, _)| i);
    &commit[..end]
}
