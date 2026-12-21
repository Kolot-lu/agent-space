//! Classification of skill changeset kinds.

use super::test_helpers::policy;
use super::{ChangeClass, ChangeKind};
use crate::{AutonomyMode, RoleFilter, RoleName, SkillInput, SkillName, SkillSource, TaskId};
use uuid::Uuid;

#[test]
fn skill_kind_classes_and_role_subset() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    let ui = RoleName::new("ui").expect("role");
    let core = RoleName::new("core").expect("role");
    let cases = [
        (add_skill(), ChangeClass::Sensitive),
        (
            ChangeKind::RemoveSkill { name: skill_name() },
            ChangeClass::Safe,
        ),
        (
            ChangeKind::AttachSkill {
                task: TaskId::from_uuid(Uuid::from_u128(4)),
                skill: skill_name(),
            },
            ChangeClass::Safe,
        ),
        (
            ChangeKind::SetSkillRoles {
                name: skill_name(),
                from: RoleFilter::Roles(vec![core.clone(), ui.clone()]),
                roles: RoleFilter::Roles(vec![core]),
            },
            ChangeClass::Safe,
        ),
        (
            ChangeKind::SetSkillRoles {
                name: skill_name(),
                from: RoleFilter::Roles(vec![ui]),
                roles: RoleFilter::All,
            },
            ChangeClass::Sensitive,
        ),
    ];
    for (kind, class) in cases {
        assert_eq!(kind.class(&current), class);
    }
}

fn skill_name() -> SkillName {
    SkillName::new("nsh").expect("name")
}

fn add_skill() -> ChangeKind {
    ChangeKind::AddSkill {
        input: SkillInput::new(
            skill_name(),
            SkillSource::Git {
                url: "https://git.example/nsh".into(),
                rev: None,
            },
            RoleFilter::All,
        )
        .expect("input"),
    }
}
