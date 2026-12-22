//! Context-pack hint for keeping large output and whole files out of context.

/// One line in every worker context pack: how to keep large output and whole files out of context.
pub(super) const BUDGET_LINE: &str = "Context budget: run tests, builds and linters through run_command \
(you get a short digest; page the full log with search_command_output / read_command_output). Use \
get_code_map and search_memory before opening files; read files by line range, not whole.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_line_is_one_short_line() {
        assert!(!BUDGET_LINE.contains('\n'));
        assert!(BUDGET_LINE.len() <= 300);
    }

    #[test]
    fn budget_line_snapshot() {
        insta::assert_snapshot!("budget_line", BUDGET_LINE);
    }
}
