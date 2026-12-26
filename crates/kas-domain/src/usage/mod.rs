//! Token accounting: per-turn totals, the usage ledger and standing budgets.

mod budget;
#[cfg(test)]
mod budget_tests;
mod ledger;

pub use budget::{
    BudgetLevel, BudgetPeriod, BudgetScope, BudgetStatus, TokenBudget, token_percent,
};
pub use ledger::{DailyTokens, UsageEntry, UsageGroup, UsageRow, UsageWindow};

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign};

/// Aggregated token counts for a turn or lifetime of an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    /// Prompt / input tokens.
    pub input: u64,
    /// Completion / output tokens.
    pub output: u64,
    /// Tokens read from cache.
    pub cache_read: u64,
    /// Tokens written to cache.
    pub cache_write: u64,
}

impl TokenUsage {
    /// Saturating sum of all token fields.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write)
    }
}

/// How full an agent's context window is right now (a snapshot, not billed tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContextUsage {
    /// Tokens currently held in the context window.
    pub used_tokens: u64,
    /// Size of the context window, in tokens.
    pub window_tokens: u64,
}

impl Add for TokenUsage {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            input: self.input.saturating_add(rhs.input),
            output: self.output.saturating_add(rhs.output),
            cache_read: self.cache_read.saturating_add(rhs.cache_read),
            cache_write: self.cache_write.saturating_add(rhs.cache_write),
        }
    }
}

impl AddAssign for TokenUsage {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_saturates_at_u64_max() {
        let left = TokenUsage {
            input: u64::MAX,
            output: 1,
            cache_read: 0,
            cache_write: 0,
        };
        let right = TokenUsage {
            input: 10,
            output: u64::MAX,
            cache_read: u64::MAX,
            cache_write: 5,
        };
        let sum = left + right;
        assert_eq!(sum.input, u64::MAX);
        assert_eq!(sum.output, u64::MAX);
        assert_eq!(sum.cache_read, u64::MAX);
        assert_eq!(sum.cache_write, 5);
        assert_eq!(sum.total(), u64::MAX);
    }
}
