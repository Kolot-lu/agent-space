//! `go test` progress.

use super::tests_state::{Outcome, TestsState, feed_tests, no_hook};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for `go test` output.
#[derive(Debug, Default)]
pub(crate) struct GoTestParser {
    state: TestsState,
}

impl ProgressParser for GoTestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            no_hook,
            |_| None,
            parse_result_line,
            no_hook,
        )
    }
}

fn parse_result_line(line: &str) -> Option<Outcome> {
    if let Some(rest) = line.strip_prefix("--- PASS:")
        && !rest.trim().is_empty()
    {
        return Some(Outcome::Passed);
    }
    if let Some(rest) = line.strip_prefix("--- FAIL:")
        && !rest.trim().is_empty()
    {
        return Some(Outcome::Failed);
    }
    if let Some(rest) = line.strip_prefix("--- SKIP:")
        && !rest.trim().is_empty()
    {
        return Some(Outcome::Skipped);
    }
    None
}
