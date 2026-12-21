//! Classification, validation and class assignment of changesets.

use super::test_helpers::{
    changeset, id, import_secrets, model, policy, project, role, rule_input,
};
use super::{ChangeAuthor, ChangeClass, ChangeKind, Changeset, ItemStatus};
use crate::{
    AutonomyMode, AutonomyPolicy, DomainError, McpServerInput, McpServerName, McpTransport,
    RoleFilter, RoleName,
};
use time::OffsetDateTime;

#[test]
fn classification_table() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    assert_eq!(
        ChangeKind::SetRoleModel {
            role: role(),
            choice: Some(model()),
        }
        .class(&current),
        ChangeClass::Safe
    );
    assert_eq!(
        ChangeKind::ProposeRule {
            input: rule_input()
        }
        .class(&current),
        ChangeClass::Safe
    );
    assert_eq!(ChangeKind::StartIndexing.class(&current), ChangeClass::Safe);
    assert_eq!(import_secrets().class(&current), ChangeClass::Sensitive);

    let raise_mode = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Auto, 3, Some(1_000), Some(30)),
    };
    assert_eq!(raise_mode.class(&current), ChangeClass::Sensitive);

    let lower_mode = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Manual, 3, Some(1_000), Some(30)),
    };
    assert_eq!(lower_mode.class(&current), ChangeClass::Safe);

    let raise_tokens = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Semi, 3, Some(2_000), Some(30)),
    };
    assert_eq!(raise_tokens.class(&current), ChangeClass::Sensitive);

    let lower_tokens = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Semi, 3, Some(500), Some(30)),
    };
    assert_eq!(lower_tokens.class(&current), ChangeClass::Safe);

    let unlimited = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Semi, 3, None, Some(30)),
    };
    assert_eq!(unlimited.class(&current), ChangeClass::Sensitive);

    let raise_failures = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Semi, 4, Some(1_000), Some(30)),
    };
    assert_eq!(raise_failures.class(&current), ChangeClass::Sensitive);

    let lower_failures = ChangeKind::SetAutonomy {
        policy: policy(AutonomyMode::Semi, 2, Some(1_000), Some(30)),
    };
    assert_eq!(lower_failures.class(&current), ChangeClass::Safe);

    assert_eq!(add_server().class(&current), ChangeClass::Sensitive);
    assert_eq!(
        ChangeKind::SetMcpServerEnabled {
            name: server_name(),
            enabled: true,
        }
        .class(&current),
        ChangeClass::Sensitive
    );
    assert_eq!(
        ChangeKind::SetMcpServerEnabled {
            name: server_name(),
            enabled: false,
        }
        .class(&current),
        ChangeClass::Safe
    );
    assert_eq!(
        ChangeKind::RemoveMcpServer {
            name: server_name()
        }
        .class(&current),
        ChangeClass::Safe
    );
    let ui = RoleName::new("ui").expect("role");
    let core = RoleName::new("core").expect("role");
    assert_eq!(
        ChangeKind::SetMcpServerRoles {
            name: server_name(),
            from: RoleFilter::Roles(vec![ui.clone(), core]),
            roles: RoleFilter::Roles(vec![ui]),
        }
        .class(&current),
        ChangeClass::Safe
    );
    assert_eq!(
        ChangeKind::SetMcpServerRoles {
            name: server_name(),
            from: RoleFilter::Roles(vec![RoleName::new("ui").expect("role")]),
            roles: RoleFilter::All,
        }
        .class(&current),
        ChangeClass::Sensitive
    );
    assert_eq!(
        ChangeKind::SetSecretRoles {
            secret: crate::SecretId::from_uuid(uuid::Uuid::from_u128(9)),
            name: crate::SecretName::new("API_TOKEN").expect("name"),
            from: RoleFilter::All,
            roles: RoleFilter::Roles(vec![RoleName::new("core").expect("role")]),
        }
        .class(&current),
        ChangeClass::Sensitive
    );
}

fn server_name() -> McpServerName {
    McpServerName::new("github").expect("name")
}

fn add_server() -> ChangeKind {
    let input = McpServerInput::new(
        server_name(),
        McpTransport::Stdio {
            command: "npx".into(),
            args: Vec::new(),
            env: Vec::new(),
        },
        RoleFilter::All,
    )
    .expect("input");
    ChangeKind::AddMcpServer { input }
}

#[test]
fn new_validates_reason_and_item_count() {
    let current = AutonomyPolicy::new_default();
    let kinds = vec![ChangeKind::StartIndexing];
    let empty = Changeset::new(
        id(1),
        project(),
        ChangeAuthor::User,
        "   ".into(),
        kinds.clone(),
        &current,
        OffsetDateTime::UNIX_EPOCH,
    );
    assert!(matches!(
        empty,
        Err(DomainError::Invalid {
            field: "reason",
            ..
        })
    ));
    let long = Changeset::new(
        id(1),
        project(),
        ChangeAuthor::User,
        "x".repeat(501),
        kinds.clone(),
        &current,
        OffsetDateTime::UNIX_EPOCH,
    );
    assert!(matches!(
        long,
        Err(DomainError::Invalid {
            field: "reason",
            ..
        })
    ));
    let none = Changeset::new(
        id(1),
        project(),
        ChangeAuthor::User,
        "ok".into(),
        Vec::new(),
        &current,
        OffsetDateTime::UNIX_EPOCH,
    );
    assert!(matches!(
        none,
        Err(DomainError::Invalid { field: "items", .. })
    ));
    let too_many = Changeset::new(
        id(1),
        project(),
        ChangeAuthor::User,
        "ok".into(),
        vec![ChangeKind::StartIndexing; 201],
        &current,
        OffsetDateTime::UNIX_EPOCH,
    );
    assert!(matches!(
        too_many,
        Err(DomainError::Invalid { field: "items", .. })
    ));
}

#[test]
fn new_assigns_index_and_class() {
    let current = AutonomyPolicy::new_default();
    let sheet = changeset(vec![ChangeKind::StartIndexing, import_secrets()], &current);
    assert_eq!(sheet.reason(), "apply settings");
    assert_eq!(sheet.items().len(), 2);
    assert_eq!(sheet.items()[0].index(), 0);
    assert_eq!(sheet.items()[0].class(), ChangeClass::Safe);
    assert_eq!(sheet.items()[1].index(), 1);
    assert_eq!(sheet.items()[1].class(), ChangeClass::Sensitive);
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Pending));
    assert!(sheet.items()[0].undo().is_none());
    assert!(sheet.open());
}

#[test]
fn system_author_round_trips_as_system() {
    let current = AutonomyPolicy::new_default();
    let sheet = Changeset::new(
        id(1),
        project(),
        ChangeAuthor::System,
        "onboarding".into(),
        vec![ChangeKind::StartIndexing],
        &current,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("changeset");
    let json = serde_json::to_value(&sheet).expect("encode");
    assert_eq!(json["author"]["type"], "system");
    let back: Changeset = serde_json::from_value(json).expect("decode");
    assert_eq!(back.author(), &ChangeAuthor::System);
    assert_eq!(back, sheet);
}
