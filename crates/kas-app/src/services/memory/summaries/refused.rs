//! Trees whose summary was refused as a chat reply, left alone for a while. In memory only.

use super::lock;
use kas_domain::{ProjectId, RepoId};
use std::collections::HashMap;
use std::sync::Mutex;
use time::{Duration, OffsetDateTime};

/// How long a refused summary of one tree is not asked for again.
const PAUSE: Duration = Duration::hours(6);

/// One folder of one repository at one tree hash.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct RefusedTree {
    pub(super) project: ProjectId,
    pub(super) repo: RepoId,
    pub(super) path: String,
    pub(super) tree: String,
}

/// Running pauses; expired ones are dropped on every use.
#[derive(Default)]
pub(crate) struct Refusals {
    until: Mutex<HashMap<RefusedTree, OffsetDateTime>>,
}

impl Refusals {
    pub(super) fn pause(&self, refused: RefusedTree, now: OffsetDateTime) {
        let mut until = lock(&self.until);
        until.retain(|_, end| *end > now);
        until.insert(refused, now.checked_add(PAUSE).unwrap_or(now));
    }

    pub(super) fn holds(&self, tree: &RefusedTree, now: OffsetDateTime) -> bool {
        let mut until = lock(&self.until);
        until.retain(|_, end| *end > now);
        until.contains_key(tree)
    }
}

#[cfg(test)]
mod tests {
    use super::{PAUSE, Refusals, RefusedTree, lock};
    use kas_domain::{ProjectId, RepoId};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn tree(path: &str) -> RefusedTree {
        RefusedTree {
            project: ProjectId::from_uuid(Uuid::from_u128(1)),
            repo: RepoId::from_uuid(Uuid::from_u128(2)),
            path: path.into(),
            tree: "h".into(),
        }
    }

    #[test]
    fn expired_pauses_are_dropped() {
        let refusals = Refusals::default();
        let start = OffsetDateTime::UNIX_EPOCH;
        refusals.pause(tree("a"), start);
        refusals.pause(tree("b"), start + PAUSE);
        assert_eq!(lock(&refusals.until).len(), 1);
        assert!(!refusals.holds(&tree("a"), start + PAUSE));
        assert!(refusals.holds(&tree("b"), start + PAUSE));
    }
}
