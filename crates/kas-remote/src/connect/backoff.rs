//! Reconnect delays: 1 s doubling up to 60 s.

use std::time::Duration;

const START: Duration = Duration::from_secs(1);
const CEILING: Duration = Duration::from_secs(60);

/// The schedule of waits between connection attempts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Backoff {
    next: Duration,
}

impl Backoff {
    pub(crate) const fn new() -> Self {
        Self { next: START }
    }

    /// The wait before the next attempt; the one after is twice as long, up to the ceiling.
    pub(crate) fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = (self.next * 2).min(CEILING);
        delay
    }

    pub(crate) const fn reset(&mut self) {
        self.next = START;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_to_the_ceiling_and_resets() {
        let mut backoff = Backoff::new();
        let seconds: Vec<u64> = (0..9).map(|_| backoff.next_delay().as_secs()).collect();
        assert_eq!(seconds, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        backoff.reset();
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }
}
