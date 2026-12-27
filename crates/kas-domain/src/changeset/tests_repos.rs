//! Classification of repository role and primary-repo kinds.

use super::test_helpers::policy;
use super::{ChangeClass, ChangeKind};
use crate::{AutonomyMode, RepoAccess, RepoId, RoleName};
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

#[test]
fn repo_access_is_safe_only_when_narrower() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    let repo = RepoId::from_uuid(Uuid::from_u128(3));
    let role = RoleName::new("ui").expect("role");
    let kind = |from, access| ChangeKind::SetRepoAccess {
        repo,
        name: "shared".into(),
        role: role.clone(),
        from,
        access,
        reset: false,
    };
    let cases = [
        (RepoAccess::Write, RepoAccess::Read, ChangeClass::Safe),
        (RepoAccess::Read, RepoAccess::None, ChangeClass::Safe),
        (RepoAccess::None, RepoAccess::Read, ChangeClass::Sensitive),
        (RepoAccess::Read, RepoAccess::Write, ChangeClass::Sensitive),
        (RepoAccess::Read, RepoAccess::Read, ChangeClass::Sensitive),
    ];
    for (from, access, class) in cases {
        assert_eq!(kind(from, access).class(&current), class);
    }
}

#[test]
fn project_icon_is_safe_and_needs_a_png_or_jpeg_inside_the_repo() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    let repo = RepoId::from_uuid(Uuid::from_u128(3));
    let kind = |path: &str| ChangeKind::SetProjectIcon {
        repo,
        relative: path.into(),
    };
    assert_eq!(kind("assets/logo.png").class(&current), ChangeClass::Safe);
    for ok in ["assets/logo.png", "public/icon.JPG", "brand/mark.jpeg"] {
        assert!(kind(ok).validate().is_ok(), "{ok}");
    }
    for bad in [
        "",
        "/abs/logo.png",
        "../logo.png",
        ".git/logo.png",
        "assets/logo.svg",
        "favicon.ico",
        "logo",
    ] {
        assert!(kind(bad).validate().is_err(), "{bad}");
    }
}
