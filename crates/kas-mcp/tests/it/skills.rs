//! Coordinator skill list/attach and worker `get_skill`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::http::{call_coord_tool, call_worker_tool};
use crate::common::fixture::fixture;
use kas_app::ProjectScope;
use kas_app::testing::{assign_and_start, create_titled_task, write_skill_folder};
use kas_domain::{RoleFilter, RoleName, SkillInput, SkillName, SkillSource};

#[tokio::test]
async fn list_attach_and_get_skill() {
    let fx = fixture("kas-mcp-skills").await;
    add_folder_skill(&fx, "nsh", "Build nsh apps", RoleFilter::All).await;
    let listed = call_coord_tool(&fx, "list_skills", "{}").await;
    assert!(listed.contains("nsh — Build nsh apps"), "{listed}");
    assert!(listed.contains("source=folder"), "{listed}");
    assert!(listed.contains("project"), "{listed}");
    let task = create_titled_task(fx.app.tasks(), fx.project_id, "Ship").await;
    let attached = call_coord_tool(
        &fx,
        "attach_skill",
        &format!(r#"{{"task":"{}","skill":"nsh"}}"#, task.id()),
    )
    .await;
    assert!(attached.contains("changeset "), "{attached}");
    assert!(attached.contains("applied"), "{attached}");
    let attached_skills = fx
        .app
        .tooling()
        .expect("tooling")
        .task_skills(ProjectScope::Owner, task.id())
        .await
        .expect("task skills");
    assert!(
        attached_skills
            .iter()
            .any(|skill| skill.name().as_str() == "nsh")
    );
    assign_and_start(fx.app.tasks(), task, fx.worker_id).await;
    let body = call_worker_tool(&fx, "get_skill", r#"{"name":"nsh"}"#).await;
    assert!(body.contains("# nsh"), "{body}");
    assert!(body.contains("SKILL.md"), "{body}");
}

#[tokio::test]
async fn get_skill_missing_or_unassigned_is_not_found() {
    let fx = fixture("kas-mcp-skills-miss").await;
    add_folder_skill(
        &fx,
        "qa-only",
        "QA notes",
        RoleFilter::Roles(vec![RoleName::new("qa").unwrap()]),
    )
    .await;
    let missing = call_worker_tool(&fx, "get_skill", r#"{"name":"nope"}"#).await;
    let unassigned = call_worker_tool(&fx, "get_skill", r#"{"name":"qa-only"}"#).await;
    assert!(missing.to_lowercase().contains("not found"), "{missing}");
    assert!(
        unassigned.to_lowercase().contains("not found"),
        "{unassigned}"
    );
}

async fn add_folder_skill(
    fx: &super::common::fixture::Fixture,
    name: &str,
    description: &str,
    roles: RoleFilter,
) {
    let dir = write_skill_folder(&fx.project_root, name, description);
    fx.app
        .tooling()
        .expect("tooling")
        .add_skill(
            ProjectScope::Owner,
            fx.project_id,
            SkillInput::new(
                SkillName::new(name).unwrap(),
                SkillSource::Folder {
                    path: dir.to_string_lossy().into_owned(),
                },
                roles,
            )
            .unwrap(),
            false,
        )
        .await
        .expect("add");
}
