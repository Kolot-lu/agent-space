//! Pytest progress.

use super::tests_state::{Counts, Outcome, TestsState, counts_from_parts, feed_tests, take_u32};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for pytest output.
#[derive(Debug, Default)]
pub(crate) struct PytestParser {
    state: TestsState,
}

impl ProgressParser for PytestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            preamble_collected,
            parse_final_summary,
            parse_verbose_line,
            after_dot_row,
        )
    }
}

fn preamble_collected(line: &str, state: &mut TestsState) -> Option<CommandProgress> {
    let rest = line.strip_prefix("collected ")?;
    let (n, rest) = take_u32(rest)?;
    if rest.starts_with("item") {
        return state.set_total(n);
    }
    None
}

fn after_dot_row(line: &str, state: &mut TestsState) -> Option<CommandProgress> {
    let (passed, failed, skipped) = parse_dot_row(line)?;
    state.add_counts(passed, failed, skipped)
}

fn parse_verbose_line(line: &str) -> Option<Outcome> {
    if !line.contains("::") {
        return None;
    }
    let trimmed = line.trim_end();
    if trimmed.ends_with("PASSED") {
        return Some(Outcome::Passed);
    }
    if trimmed.ends_with("FAILED") {
        return Some(Outcome::Failed);
    }
    if trimmed.ends_with("SKIPPED") || trimmed.ends_with("XFAIL") {
        return Some(Outcome::Skipped);
    }
    None
}

fn parse_dot_row(line: &str) -> Option<(u32, u32, u32)> {
    let line = line.trim();
    if line.is_empty() || line.len() > 120 {
        return None;
    }
    if !line
        .chars()
        .all(|c| matches!(c, '.' | 'F' | 's' | 'x' | 'X' | 'E' | 'p' | 'P'))
    {
        return None;
    }
    if !line
        .chars()
        .any(|c| matches!(c, '.' | 'F' | 's' | 'x' | 'E'))
    {
        return None;
    }
    let mut passed = 0_u32;
    let mut failed = 0_u32;
    let mut skipped = 0_u32;
    for c in line.chars() {
        match c {
            '.' => passed += 1,
            'F' | 'E' => failed += 1,
            's' | 'x' | 'X' => skipped += 1,
            _ => {}
        }
    }
    if passed + failed + skipped == 0 {
        None
    } else {
        Some((passed, failed, skipped))
    }
}

fn parse_final_summary(line: &str) -> Option<Counts> {
    let line = line.trim_matches('=').trim();
    if !(line.contains("passed") || line.contains("failed") || line.contains("skipped")) {
        return None;
    }
    if line.contains("::") {
        return None;
    }
    counts_from_parts(line.split(','))
}
