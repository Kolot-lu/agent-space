//! Keeps a repeating notice from filling the coordinator's inbox.

use kas_domain::ProjectId;
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};

/// How long a project is left alone after a memory notice.
const MEMORY_NOTICE_EVERY: Duration = Duration::minutes(15);

/// When each project was last sent a notice of one kind.
#[derive(Debug, Default)]
pub(crate) struct NoticeLimit {
    last: HashMap<ProjectId, OffsetDateTime>,
}

impl NoticeLimit {
    /// Whether a memory notice may go to `project` at `now`; says yes at most once per
    /// [`MEMORY_NOTICE_EVERY`] and remembers that it did.
    pub(crate) fn allow_memory_notice(&mut self, project: ProjectId, now: OffsetDateTime) -> bool {
        if let Some(last) = self.last.get(&project)
            && now - *last < MEMORY_NOTICE_EVERY
        {
            return false;
        }
        self.last.insert(project, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(n: u128) -> ProjectId {
        ProjectId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn at(minutes: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::minutes(minutes)
    }

    #[test]
    fn one_notice_per_quarter_hour_per_project() {
        let mut limit = NoticeLimit::default();
        assert!(limit.allow_memory_notice(project(1), at(0)));
        assert!(!limit.allow_memory_notice(project(1), at(1)));
        assert!(!limit.allow_memory_notice(project(1), at(14)));
        assert!(limit.allow_memory_notice(project(1), at(15)));
        assert!(!limit.allow_memory_notice(project(1), at(16)));
    }

    #[test]
    fn projects_do_not_share_the_wait() {
        let mut limit = NoticeLimit::default();
        assert!(limit.allow_memory_notice(project(1), at(0)));
        assert!(limit.allow_memory_notice(project(2), at(1)));
    }
}
