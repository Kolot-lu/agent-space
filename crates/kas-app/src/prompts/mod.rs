//! Provider-neutral prompt templates embedded at compile time.

/// Bootstrap system prompt for a project coordinator agent.
pub const COORDINATOR: &str = include_str!("coordinator.md");

/// Prompt prepended when the daemon delivers unread inbox messages into a live session.
pub const INBOX: &str = include_str!("inbox.md");

/// Onboarding checklist appended to the coordinator note after a project scan.
pub const ONBOARDING: &str = include_str!("onboarding.md");

/// Prompt template for the optional reviewer agent.
pub const REVIEWER: &str = include_str!("reviewer.md");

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
        assert!(lower.contains("update_project"));
        assert!(
            lower.contains("without asking first"),
            "when identity edit is allowed, the prompt must not force asking first"
        );
    }

    #[test]
    fn coordinator_prompt_lists_question_and_settings_tools() {
        for tool in [
            "answer_question",
            "escalate_question",
            "ask_user",
            "withdraw_question",
            "propose_settings_change",
            "onboard_project",
            "ask_coordinator",
            "get_review",
            "submit_review",
            "search_command_output",
            "read_command_output",
            "get_code_map",
            "search_memory",
        ] {
            assert!(COORDINATOR.contains(tool), "missing {tool}");
        }
    }

    #[test]
    fn coordinator_prompt_snapshot() {
        insta::assert_snapshot!("coordinator_prompt", COORDINATOR);
    }

    #[test]
    fn reviewer_prompt_is_bounded_and_names_submit_review() {
        assert!(REVIEWER.lines().count() <= 40);
        assert!(REVIEWER.contains("submit_review"));
        let lower = REVIEWER.to_ascii_lowercase();
        assert!(!lower.contains("claude-agent"));
        assert!(!lower.contains("cursor-agent"));
    }

    #[test]
    fn onboarding_prompt_is_bounded_and_never_asks_for_secret_values() {
        assert!(ONBOARDING.lines().count() <= 40);
        let lower = ONBOARDING.to_ascii_lowercase();
        for tool in [
            "get_onboarding_findings",
            "propose_settings_change",
            "set_role_model",
            "post_status",
            "page:secrets",
            "set_repo_access",
            "set_project_icon",
            "send_message",
            "rule_proposals",
        ] {
            assert!(lower.contains(tool), "missing {tool}");
        }
        assert!(lower.contains("never ask for secret values"));
        assert!(lower.contains("never open, print or grep `.env` files"));
        assert!(!lower.contains("import_secrets"));
        assert!(lower.contains("do not propose a plan"));
        assert!(lower.contains("build and record the plan together"));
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
