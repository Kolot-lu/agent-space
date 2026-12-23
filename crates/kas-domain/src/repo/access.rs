//! Per-role access to a repository: write (assigned), read-only snapshot, or none.

use super::Repo;
use crate::RoleName;
use serde::{Deserialize, Serialize};

/// What a role may do with a repository. Ordered widest first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoAccess {
    /// Own branch in the repo, reviewed and merged (today's `roles`).
    Write,
    /// Detached read-only snapshot; nothing is reviewed or merged.
    Read,
    /// No access.
    #[default]
    None,
}

impl RepoAccess {
    /// Rank used to compare widths: higher is wider.
    fn width(self) -> u8 {
        match self {
            Self::Write => 2,
            Self::Read => 1,
            Self::None => 0,
        }
    }

    /// Whether `self` grants strictly less than `other`.
    #[must_use]
    pub fn is_narrower_than(self, other: Self) -> bool {
        self.width() < other.width()
    }
}

impl Repo {
    /// Roles that may only read this repository.
    #[must_use]
    pub fn readers(&self) -> &[RoleName] {
        &self.readers
    }

    /// Access of `role`: listed in `roles` → Write, in `readers` → Read, else None.
    #[must_use]
    pub fn access_of(&self, role: &RoleName) -> RepoAccess {
        if self.roles.contains(role) {
            RepoAccess::Write
        } else if self.readers.contains(role) {
            RepoAccess::Read
        } else {
            RepoAccess::None
        }
    }

    /// Sets the access of `role`, moving it between `roles` and `readers` (kept disjoint).
    pub fn set_access(&mut self, role: &RoleName, access: RepoAccess) {
        self.roles.retain(|item| item != role);
        self.readers.retain(|item| item != role);
        match access {
            RepoAccess::Write => self.roles.push(role.clone()),
            RepoAccess::Read => self.readers.push(role.clone()),
            RepoAccess::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::abs_path;
    use crate::{ProjectId, RepoId, RepoName};
    use uuid::Uuid;

    fn repo() -> Repo {
        Repo::new(
            RepoId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
            RepoName::new("shared").unwrap(),
            abs_path("shared"),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap()
    }

    #[test]
    fn set_access_keeps_roles_and_readers_disjoint() {
        let mut repo = repo();
        let ui = RoleName::new("ui").unwrap();
        repo.set_access(&ui, RepoAccess::Write);
        assert_eq!(repo.access_of(&ui), RepoAccess::Write);
        repo.set_access(&ui, RepoAccess::Read);
        assert_eq!(repo.access_of(&ui), RepoAccess::Read);
        assert_eq!(repo.roles(), &[] as &[RoleName]);
        assert_eq!(repo.readers(), std::slice::from_ref(&ui));
        repo.set_access(&ui, RepoAccess::None);
        assert_eq!(repo.access_of(&ui), RepoAccess::None);
        assert_eq!(repo.readers(), &[] as &[RoleName]);
    }

    #[test]
    fn narrower_follows_write_read_none() {
        assert!(RepoAccess::Read.is_narrower_than(RepoAccess::Write));
        assert!(RepoAccess::None.is_narrower_than(RepoAccess::Read));
        assert!(!RepoAccess::Write.is_narrower_than(RepoAccess::Write));
    }

    #[test]
    fn old_json_without_readers_loads_empty() {
        let json = r#"{"id":"00000000-0000-0000-0000-000000000001","project_id":"00000000-0000-0000-0000-000000000002","name":"main","path":"/tmp/repo","default_branch":"main","remote":null,"roles":[]}"#;
        let repo: Repo = serde_json::from_str(json).unwrap();
        assert_eq!(repo.readers(), &[] as &[RoleName]);
    }
}
