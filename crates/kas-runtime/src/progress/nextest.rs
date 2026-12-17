//! cargo-nextest progress.

use super::tests_state::{
    Counts, Outcome, TestsState, counts_from_parts, feed_tests, no_hook, take_u32,
};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for nextest output.
#[derive(Debug, Default)]
pub(crate) struct NextestParser {
    state: TestsState,
}

impl ProgressParser for NextestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            preamble_starting,
            parse_summary,
            parse_result_line,
            no_hook,
        )
    }
}

fn preamble_starting(line: &str, state: &mut TestsState) -> Option<CommandProgress> {
    let rest = line.strip_prefix("Starting ")?;
    let (n, rest) = take_u32(rest)?;
    if rest.starts_with("test") {
        return state.set_total(n);
    }
    None
}

fn parse_result_line(line: &str) -> Option<Outcome> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("PASS")
        && (rest.starts_with([' ', '\t', '[']) || rest.is_empty())
    {
        return Some(Outcome::Passed);
    }
    if let Some(rest) = line.strip_prefix("FAIL")
        && (rest.starts_with([' ', '\t', '[']) || rest.is_empty())
    {
        return Some(Outcome::Failed);
    }
    if let Some(rest) = line.strip_prefix("SKIP")
        && (rest.starts_with([' ', '\t', '[']) || rest.is_empty())
    {
        return Some(Outcome::Skipped);
    }
    None
}

fn parse_summary(line: &str) -> Option<Counts> {
    let rest = line.strip_prefix("Summary ")?;
    let after_run = rest.split(": ").nth(1)?;
    counts_from_parts(after_run.split(','))
}
