//! Shared counters and feed driver for test-runner progress parsers.

use super::ansi::strip_ansi;
use kas_domain::CommandProgress;

/// Parsed test counters from a summary line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) passed: u32,
    pub(crate) failed: u32,
    pub(crate) skipped: u32,
    pub(crate) total: Option<u32>,
}

/// Mutable test counters; emits [`CommandProgress::Tests`] only when values change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TestsState {
    passed: u32,
    failed: u32,
    skipped: u32,
    total: Option<u32>,
    /// When true, a summary line set the counters and wins over running increments.
    summary_locked: bool,
}

impl TestsState {
    pub(crate) fn emit(&self) -> CommandProgress {
        CommandProgress::Tests {
            passed: self.passed,
            failed: self.failed,
            skipped: self.skipped,
            total: self.total,
        }
    }

    /// Sets counters from a summary line (overrides running counts).
    pub(crate) fn apply_counts(&mut self, counts: Counts) -> Option<CommandProgress> {
        let next = Self {
            passed: counts.passed,
            failed: counts.failed,
            skipped: counts.skipped,
            total: counts.total.or(self.total),
            summary_locked: true,
        };
        self.replace_if_changed(next)
    }

    /// Increments one outcome unless a summary already locked the state.
    pub(crate) fn bump(
        &mut self,
        kind: Outcome,
        total_hint: Option<u32>,
    ) -> Option<CommandProgress> {
        if self.summary_locked {
            return None;
        }
        let mut next = self.clone();
        match kind {
            Outcome::Passed => next.passed = next.passed.saturating_add(1),
            Outcome::Failed => next.failed = next.failed.saturating_add(1),
            Outcome::Skipped => next.skipped = next.skipped.saturating_add(1),
        }
        if let Some(total) = total_hint {
            next.total = Some(next.total.map_or(total, |t| t.max(total)));
        }
        self.replace_if_changed(next)
    }

    /// Adds `n` to the known total (e.g. libtest `running N tests`).
    pub(crate) fn add_total(&mut self, n: u32) -> Option<CommandProgress> {
        if self.summary_locked || n == 0 {
            return None;
        }
        let mut next = self.clone();
        next.total = Some(next.total.unwrap_or(0).saturating_add(n));
        self.replace_if_changed(next)
    }

    /// Sets total when the runner announces it once (nextest / playwright / pytest collected).
    pub(crate) fn set_total(&mut self, n: u32) -> Option<CommandProgress> {
        if self.summary_locked {
            return None;
        }
        let mut next = self.clone();
        next.total = Some(n);
        self.replace_if_changed(next)
    }

    /// Adds several outcomes in one step (pytest dot rows).
    pub(crate) fn add_counts(
        &mut self,
        passed: u32,
        failed: u32,
        skipped: u32,
    ) -> Option<CommandProgress> {
        if self.summary_locked || (passed == 0 && failed == 0 && skipped == 0) {
            return None;
        }
        let mut next = self.clone();
        next.passed = next.passed.saturating_add(passed);
        next.failed = next.failed.saturating_add(failed);
        next.skipped = next.skipped.saturating_add(skipped);
        self.replace_if_changed(next)
    }

    fn replace_if_changed(&mut self, next: Self) -> Option<CommandProgress> {
        let progress_changed = next.passed != self.passed
            || next.failed != self.failed
            || next.skipped != self.skipped
            || next.total != self.total;
        if !progress_changed {
            // Still honour summary lock without emitting a duplicate progress event.
            self.summary_locked = self.summary_locked || next.summary_locked;
            return None;
        }
        *self = next;
        Some(self.emit())
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Outcome {
    Passed,
    Failed,
    Skipped,
}

/// Shared feed path: strip ANSI → trim → preamble → summary → per-item → after.
pub(crate) fn feed_tests(
    state: &mut TestsState,
    line: &str,
    preamble: fn(&str, &mut TestsState) -> Option<CommandProgress>,
    summary: fn(&str) -> Option<Counts>,
    item: fn(&str) -> Option<Outcome>,
    after: fn(&str, &mut TestsState) -> Option<CommandProgress>,
) -> Option<CommandProgress> {
    let line = strip_ansi(line);
    let line = line.trim();
    if let Some(progress) = preamble(line, state) {
        return Some(progress);
    }
    if let Some(counts) = summary(line) {
        return state.apply_counts(counts);
    }
    if let Some(outcome) = item(line) {
        return state.bump(outcome, None);
    }
    after(line, state)
}

/// No-op hook for runners that skip preamble / after.
pub(crate) fn no_hook(_: &str, _: &mut TestsState) -> Option<CommandProgress> {
    None
}

/// Parses a leading decimal integer from `text`, returning the value and the rest.
pub(crate) fn take_u32(text: &str) -> Option<(u32, &str)> {
    let text = text.trim_start();
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    if end == 0 {
        return None;
    }
    let value = text[..end].parse().ok()?;
    Some((value, text[end..].trim_start()))
}

/// Reads `N passed|failed|skipped|…` fragments from comma-separated parts.
pub(crate) fn counts_from_parts<'a>(parts: impl Iterator<Item = &'a str>) -> Option<Counts> {
    let mut passed = 0_u32;
    let mut failed = 0_u32;
    let mut skipped = 0_u32;
    let mut total = None;
    let mut saw = false;
    for part in parts {
        let part = part.trim();
        let part = part.split(" in ").next().unwrap_or(part).trim();
        let Some((n, label)) = take_u32(part) else {
            continue;
        };
        let label = label.trim();
        if label.starts_with("passed") {
            passed = n;
            saw = true;
        } else if label.starts_with("failed") || label.starts_with("error") {
            failed = n;
            saw = true;
        } else if label.starts_with("skipped")
            || label.starts_with("ignored")
            || label.starts_with("todo")
            || label.starts_with("xfailed")
            || label.starts_with("did not run")
        {
            skipped = n;
            saw = true;
        } else if label.starts_with("total") {
            total = Some(n);
            saw = true;
        }
    }
    if !saw {
        return None;
    }
    if total.is_none() {
        total = Some(passed.saturating_add(failed).saturating_add(skipped));
    }
    Some(Counts {
        passed,
        failed,
        skipped,
        total,
    })
}
