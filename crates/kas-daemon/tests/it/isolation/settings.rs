//! Isolation rows for secrets, attachments, rules and changesets.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::run::{Case, Role, id_case, same_error_case};
use super::setup::World;
use serde_json::json;

/// Settings-side tools that take B's ids.
pub(crate) fn cases(world: &World) -> Vec<Case> {
    vec![
        same_error_case(
            "list_secrets_coord",
            "list_secrets",
            Role::Coord,
            "repo",
            world.b.repo.as_str(),
            json!({}),
        ),
        same_error_case(
            "list_secrets_worker",
            "list_secrets",
            Role::Worker,
            "repo",
            world.b.repo.as_str(),
            json!({}),
        ),
        id_case(
            "get_attachment",
            "get_attachment",
            Role::Coord,
            "id",
            world.attachment.as_str(),
            json!({}),
        ),
        id_case(
            "get_attachment_worker",
            "get_attachment",
            Role::Worker,
            "id",
            world.attachment.as_str(),
            json!({}),
        ),
        id_case(
            "retire_rule",
            "retire_rule",
            Role::Coord,
            "id",
            world.rule.as_str(),
            json!({}),
        ),
        id_case(
            "changeset_status",
            "changeset_status",
            Role::Coord,
            "id",
            world.changeset.as_str(),
            json!({}),
        ),
        id_case(
            "undo_change",
            "undo_change",
            Role::Coord,
            "id",
            world.changeset.as_str(),
            json!({}),
        ),
        id_case(
            "get_onboarding_findings",
            "get_onboarding_findings",
            Role::Coord,
            "id",
            world.findings.as_str(),
            json!({}),
        ),
    ]
}
