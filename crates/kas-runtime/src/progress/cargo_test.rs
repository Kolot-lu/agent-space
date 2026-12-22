//! libtest progress (`cargo test`).

use super::tests_state::{
    Counts, Outcome, TestsState, counts_from_parts, feed_tests, no_hook, take_u32,
};
use kas_app::ProgressParser;
use kas_domain::CommandProgress;

/// Incremental parser for rustc libtest output.
#[derive(Debug, Default)]
pub(crate) struct CargoTestParser {
    state: TestsState,
    failures: Vec<String>,
}

impl ProgressParser for CargoTestParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        if let Some(name) = failed_test_name(line)
            && !self.failures.iter().any(|f| f == &name)
        {
            self.failures.push(name);
        }
        feed_tests(
            &mut self.state,
            line,
            preamble_running,
            parse_summary,
            parse_test_line,
            no_hook,
        )
    }

    fn failures(&self) -> Vec<String> {
        self.failures.clone()
    }
}

fn failed_test_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("test ")?;
    let (name, status) = rest.rsplit_once(" ... ")?;
    (status.trim() == "FAILED").then(|| name.trim().to_owned())
}

fn preamble_running(line: &str, state: &mut TestsState) -> Option<CommandProgress> {
    let rest = line.strip_prefix("running ")?;
    let (n, rest) = take_u32(rest)?;
    if rest.starts_with("test") {
        return state.add_total(n);
    }
    None
}

fn parse_test_line(line: &str) -> Option<Outcome> {
    let rest = line.strip_prefix("test ")?;
    let status = rest.rsplit_once(" ... ")?.1.trim();
    match status {
        "ok" => Some(Outcome::Passed),
        "FAILED" => Some(Outcome::Failed),
        "ignored" | "i" => Some(Outcome::Skipped),
        _ => None,
    }
}

fn parse_summary(line: &str) -> Option<Counts> {
    let rest = line.strip_prefix("test result:")?;
    // `FAILED. 1 passed; 1 failed; …` — skip non-digit prefixes in each segment.
    let normalized: Vec<String> = rest
        .split(';')
        .filter_map(|part| {
            let part = part.trim();
            let start = part.find(|c: char| c.is_ascii_digit())?;
            Some(part[start..].to_owned())
        })
        .collect();
    counts_from_parts(normalized.iter().map(String::as_str))
}
