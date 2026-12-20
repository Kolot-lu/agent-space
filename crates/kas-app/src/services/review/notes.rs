//! Merge commit messages, send-back note text, and coordinator / approve notes.

const SEND_BACK_PREFIX: &str = "Changes requested on \"";
const SEND_BACK_MARK: &str = "\": ";

/// Body of the assignee note written by [`super::ReviewService::send_back`].
pub(crate) fn format_send_back_body(title: &str, comment: &str) -> String {
    format!("{SEND_BACK_PREFIX}{title}{SEND_BACK_MARK}{comment}")
}

/// Title and comment from a [`format_send_back_body`] body.
///
/// The comment is the text after the first `": "`. `None` when the body is not a send-back note.
pub(crate) fn parse_send_back_body(body: &str) -> Option<(String, String)> {
    let rest = body.strip_prefix(SEND_BACK_PREFIX)?;
    let mark = rest.find(SEND_BACK_MARK)?;
    let title = rest[..mark].to_owned();
    let comment = rest[mark + SEND_BACK_MARK.len()..].to_owned();
    if title.is_empty() {
        None
    } else {
        Some((title, comment))
    }
}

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

#[cfg(test)]
mod tests {
    use super::{format_send_back_body, parse_send_back_body};

    #[test]
    fn send_back_body_round_trip_keeps_quoted_titles() {
        let body = format_send_back_body("Say \"hello\"", "fix the parser");
        let parsed = parse_send_back_body(&body).expect("parse");
        assert_eq!(parsed, ("Say \"hello\"".into(), "fix the parser".into()));
        assert!(parse_send_back_body("unrelated note").is_none());
    }
}
