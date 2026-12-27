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

    /// Roles explicitly refused access.
    #[must_use]
    pub fn denied(&self) -> &[RoleName] {
        &self.denied
    }

    /// The access chosen for `role`, or `None` when nobody ever chose one. What the role
    /// actually gets is [`crate::Project::access_for`].
    #[must_use]
    pub fn chosen_access(&self, role: &RoleName) -> Option<RepoAccess> {
        if self.roles.contains(role) {
            Some(RepoAccess::Write)
        } else if self.readers.contains(role) {
            Some(RepoAccess::Read)
        } else {
            self.denied.contains(role).then_some(RepoAccess::None)
        }
    }

    /// Records the access of `role`; `roles`, `readers` and `denied` stay disjoint.
    pub fn set_access(&mut self, role: &RoleName, access: RepoAccess) {
        self.clear_access(role);
        match access {
            RepoAccess::Write => self.roles.push(role.clone()),
            RepoAccess::Read => self.readers.push(role.clone()),
            RepoAccess::None => self.denied.push(role.clone()),
        }
    }

    /// Forgets the choice for `role`, so the default applies again.
    pub fn clear_access(&mut self, role: &RoleName) {
        self.roles.retain(|item| item != role);
        self.readers.retain(|item| item != role);
        self.denied.retain(|item| item != role);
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
        assert_eq!(repo.chosen_access(&ui), Some(RepoAccess::Write));
        repo.set_access(&ui, RepoAccess::Read);
        assert_eq!(repo.chosen_access(&ui), Some(RepoAccess::Read));
        assert_eq!(repo.roles(), &[] as &[RoleName]);
        assert_eq!(repo.readers(), std::slice::from_ref(&ui));
        repo.set_access(&ui, RepoAccess::None);
        assert_eq!(repo.chosen_access(&ui), Some(RepoAccess::None));
        assert_eq!(repo.readers(), &[] as &[RoleName]);
        repo.clear_access(&ui);
        assert_eq!(repo.chosen_access(&ui), None);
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
