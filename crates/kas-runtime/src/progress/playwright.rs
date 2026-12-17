//! Playwright test progress.

use super::tests_state::{
    Counts, Outcome, TestsState, counts_from_parts, feed_tests, no_hook, take_u32,
};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for Playwright output.
#[derive(Debug, Default)]
pub(crate) struct PlaywrightParser {
    state: TestsState,
}

impl ProgressParser for PlaywrightParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            preamble_running_or_bracket,
            parse_final_summary,
            parse_result_mark,
            no_hook,
        )
    }
}

fn preamble_running_or_bracket(line: &str, state: &mut TestsState) -> Option<CommandProgress> {
    if let Some(rest) = line.strip_prefix("Running ")
        && let Some((n, rest)) = take_u32(rest)
        && rest.starts_with("test")
    {
        return state.set_total(n);
    }
    let (_n, total) = parse_bracket_progress(line)?;
    state.set_total(total)
}

fn parse_result_mark(line: &str) -> Option<Outcome> {
    let trimmed = line.trim_start_matches(|c: char| c.is_whitespace());
    if trimmed.starts_with('✓') {
        return Some(Outcome::Passed);
    }
    if trimmed.starts_with('✘') || trimmed.starts_with('×') || trimmed.starts_with('✗') {
        return Some(Outcome::Failed);
    }
    if looks_like_playwright_skip(trimmed) {
        return Some(Outcome::Skipped);
    }
    None
}

fn looks_like_playwright_skip(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('-') else {
        return false;
    };
    rest.trim_start()
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit())
}

fn parse_bracket_progress(line: &str) -> Option<(u32, u32)> {
    let rest = line.trim_start().strip_prefix('[')?;
    let (n_str, rest) = rest.split_once('/')?;
    let (total_str, _) = rest.split_once(']')?;
    let n = n_str.parse().ok()?;
    let total = total_str.parse().ok()?;
    Some((n, total))
}

fn parse_final_summary(line: &str) -> Option<Counts> {
    let line = line.trim();
    if !(line.contains("passed") || line.contains("failed") || line.contains("skipped")) {
        return None;
    }
    if line.starts_with('[') || line.starts_with('✓') || line.starts_with('✘') {
        return None;
    }
    counts_from_parts(line.split(','))
}
