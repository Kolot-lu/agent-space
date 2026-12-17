//! Jest progress.

use super::tests_state::{Counts, Outcome, TestsState, counts_from_parts, feed_tests, no_hook};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for Jest output.
#[derive(Debug, Default)]
pub(crate) struct JestParser {
    state: TestsState,
}

impl ProgressParser for JestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            no_hook,
            parse_tests_summary,
            parse_file_line,
            no_hook,
        )
    }
}

fn parse_file_line(line: &str) -> Option<Outcome> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("PASS ")
        && !rest.is_empty()
    {
        return Some(Outcome::Passed);
    }
    if let Some(rest) = line.strip_prefix("FAIL ")
        && !rest.is_empty()
    {
        return Some(Outcome::Failed);
    }
    None
}

/// `Tests:       3 failed, 120 passed, 123 total`
pub(crate) fn parse_tests_summary(line: &str) -> Option<Counts> {
    let rest = line.strip_prefix("Tests:")?.trim_start();
    counts_from_parts(rest.split(','))
}
