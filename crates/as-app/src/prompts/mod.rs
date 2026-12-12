//! Provider-neutral prompt templates embedded at compile time (ARCHITECTURE §15).

/// Bootstrap system prompt for a project coordinator agent.
pub const COORDINATOR: &str = include_str!("coordinator.md");

/// Prompt prepended when the daemon delivers unread inbox messages into a live session.
pub const INBOX: &str = include_str!("inbox.md");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinator_prompt_is_bounded_and_neutral() {
        assert!(COORDINATOR.len() > 200);
        assert!(COORDINATOR.lines().count() <= 60);
        let lower = COORDINATOR.to_ascii_lowercase();
        assert!(!lower.contains("claude-agent"));
        assert!(!lower.contains("cursor-agent"));
    }

    #[test]
    fn inbox_prompt_is_bounded_and_neutral() {
        assert!(INBOX.len() > 100);
        assert!(INBOX.lines().count() <= 60);
        let lower = INBOX.to_ascii_lowercase();
        assert!(!lower.contains("claude-agent"));
        assert!(!lower.contains("cursor-agent"));
    }
}
