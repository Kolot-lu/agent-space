//! Classification of repository role and primary-repo kinds.

use super::test_helpers::policy;
use super::{ChangeClass, ChangeKind};
use crate::{AutonomyMode, RepoId, RoleName};
use uuid::Uuid;

#[test]
fn repo_role_subset_is_safe_and_primary_is_sensitive() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    let repo = RepoId::from_uuid(Uuid::from_u128(3));
    let core = RoleName::new("core").expect("role");
    let ui = RoleName::new("ui").expect("role");
    let cases = [
        (
            ChangeKind::SetRepoRoles {
                repo,
                name: "backend".into(),
                from: vec![core.clone(), ui],
                roles: vec![core],
            },
            ChangeClass::Safe,
        ),
        (
            ChangeKind::SetRepoRoles {
                repo,
                name: "backend".into(),
                from: Vec::new(),
                roles: vec![RoleName::new("core").expect("role")],
            },
            ChangeClass::Sensitive,
        ),
        (
            ChangeKind::SetPrimaryRepo {
                repo,
                name: "frontend".into(),
                from: None,
            },
            ChangeClass::Sensitive,
        ),
    ];
    for (kind, class) in cases {
        assert_eq!(kind.class(&current), class);
    }
}
