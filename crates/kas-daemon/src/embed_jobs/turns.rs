//! Whose turn it is to embed: each project gets a few batches, then the next one.

use kas_domain::ProjectId;
use std::collections::{HashSet, VecDeque};

/// Batches one project embeds before the next one has its turn.
pub(super) const TURN_BATCHES: usize = 4;

/// Rounds of turns until the backlogs are drained. A round lists the projects anew, so a new
/// project waits at most one round.
#[derive(Default)]
pub(super) struct Turns {
    /// Projects still to have their turn in this round; the front one is next.
    round: VecDeque<ProjectId>,
    /// Projects whose batch failed; left out until the backlogs are drained.
    failed: HashSet<ProjectId>,
    /// The project the model failed to load on; it goes last in the next round.
    deferred: Option<ProjectId>,
    /// A round is open from its start until the drain ends.
    open: bool,
    /// Something was stored in this round, so another round may find more.
    progressed: bool,
}

impl Turns {
    pub(super) fn round_due(&self) -> bool {
        self.round.is_empty() && (!self.open || self.progressed)
    }

    pub(super) fn start_round(&mut self, projects: impl Iterator<Item = ProjectId>) {
        let deferred = self.deferred.take();
        let (last, mut round): (VecDeque<_>, VecDeque<_>) = projects
            .filter(|id| !self.failed.contains(id))
            .partition(|id| Some(*id) == deferred);
        round.extend(last);
        self.round = round;
        self.open = true;
        self.progressed = false;
    }

    pub(super) fn current(&self) -> Option<ProjectId> {
        self.round.front().copied()
    }

    pub(super) fn stored(&mut self) {
        self.progressed = true;
    }

    pub(super) fn end_turn(&mut self) {
        self.round.pop_front();
    }

    /// Drops the current project until the next drain.
    pub(super) fn fail(&mut self) {
        if let Some(project) = self.round.pop_front() {
            self.failed.insert(project);
        }
    }

    /// Takes the current project's turn away until the next round, where it goes last, so it is
    /// not the first one retried. That round is due even if nothing else gets stored.
    pub(super) fn postpone(&mut self) {
        self.deferred = self.round.pop_front();
        self.progressed = true;
    }

    /// Ends the drain: the next cycle starts over and retries failed projects.
    pub(super) fn finish(&mut self) {
        *self = Self::default();
    }
}
