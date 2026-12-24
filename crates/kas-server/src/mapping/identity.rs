//! Daemon identity and pending work → protocol.

use crate::StartedBy;
use crate::pending_work::WorkCounts;
use kas_protocol::{DaemonStartedBy, PendingWork};

pub(crate) fn started_by(value: StartedBy) -> DaemonStartedBy {
    match value {
        StartedBy::App => DaemonStartedBy::App,
        StartedBy::Service => DaemonStartedBy::Service,
        StartedBy::Manual => DaemonStartedBy::Manual,
    }
}

pub(crate) fn pending_work(counts: WorkCounts) -> PendingWork {
    PendingWork {
        working_agents: counts.working_agents,
        queued_starts: counts.queued_starts,
        waiting_for_limit: counts.waiting_for_limit,
        commands: counts.commands,
        merges: counts.merges,
        updating: counts.updating,
    }
}
