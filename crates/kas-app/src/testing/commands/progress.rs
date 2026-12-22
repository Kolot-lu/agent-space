//! Fake progress parsers for command output.

use crate::ports::{ProgressParser, ProgressParsers};
use kas_domain::CommandProgress;

/// Parser that maps lines `progress P F S T` to [`CommandProgress::Tests`].
///
/// Lines `FAIL <name>` append to [`Self::failures`].
#[derive(Debug, Default)]
pub struct FakeProgressParser {
    failures: Vec<String>,
}

impl ProgressParser for FakeProgressParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        if let Some(name) = line.strip_prefix("FAIL ") {
            let name = name.trim();
            if !name.is_empty() && !self.failures.iter().any(|f| f == name) {
                self.failures.push(name.to_owned());
            }
            return None;
        }
        let mut parts = line.split_whitespace();
        if parts.next() != Some("progress") {
            return None;
        }
        let passed = parts.next()?.parse().ok()?;
        let failed = parts.next()?.parse().ok()?;
        let skipped = parts.next()?.parse().ok()?;
        let total = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total: Some(total),
        })
    }

    fn failures(&self) -> Vec<String> {
        self.failures.clone()
    }
}

/// [`ProgressParsers`] that always returns a [`FakeProgressParser`].
#[derive(Debug, Default, Clone, Copy)]
pub struct FakeProgressParsers;

impl FakeProgressParsers {
    /// Creates the fake registry.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl ProgressParsers for FakeProgressParsers {
    fn for_argv(&self, _argv: &[String]) -> Option<Box<dyn ProgressParser>> {
        Some(Box::new(FakeProgressParser::default()))
    }
}
