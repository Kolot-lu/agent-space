//! Vitest progress.

use super::jest::parse_tests_summary;
use super::tests_state::{Counts, Outcome, TestsState, feed_tests, no_hook, take_u32};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for Vitest output.
#[derive(Debug, Default)]
pub(crate) struct VitestParser {
    state: TestsState,
}

impl ProgressParser for VitestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        feed_tests(
            &mut self.state,
            line,
            no_hook,
            parse_summary,
            parse_file_or_case,
            no_hook,
        )
    }
}

fn parse_summary(line: &str) -> Option<Counts> {
    parse_tests_summary(line).or_else(|| parse_vitest_tests_line(line))
}

fn parse_file_or_case(line: &str) -> Option<Outcome> {
    let line = line.trim_start();
    if line.starts_with("PASS ") || line.starts_with('✓') {
        return Some(Outcome::Passed);
    }
    if line.starts_with("FAIL ") || line.starts_with('×') || line.starts_with('✗') {
        return Some(Outcome::Failed);
    }
    if line.starts_with("SKIP ") || line.starts_with('↓') || line.starts_with('○') {
        return Some(Outcome::Skipped);
    }
    None
}

/// `Tests  3 failed | 120 passed (123)`
fn parse_vitest_tests_line(line: &str) -> Option<Counts> {
    let rest = line.strip_prefix("Tests")?.trim_start();
    let mut passed = 0_u32;
    let mut failed = 0_u32;
    let mut skipped = 0_u32;
    let mut total = None;
    for part in rest.split('|') {
        let part = part.trim();
        if let Some((n, label)) = take_u32(part) {
            let label = label.trim();
            if label.starts_with("failed") {
                failed = n;
            } else if label.starts_with("passed") {
                passed = n;
            } else if label.starts_with("skipped") {
                skipped = n;
            }
        }
        if let Some(start) = part.rfind('(') {
            let inside = part[start + 1..].trim_end_matches(')');
            if let Ok(n) = inside.parse::<u32>() {
                total = Some(n);
            }
        }
    }
    if passed == 0 && failed == 0 && skipped == 0 && total.is_none() {
        return None;
    }
    Some(Counts {
        passed,
        failed,
        skipped,
        total,
    })
}
