//! Behaviour suite for [`ToolingRepo`].

use crate::AppError;
use crate::ports::{ProjectRepo, TaskRepo, ToolingRepo};
use crate::testing::suites::helpers::{save_suite_project, todo_task, unwrap_ok};
use kas_domain::{
    McpServerConfig, McpServerId, McpServerInput, McpServerName, McpTransport, ProjectId,
    RoleFilter, Skill, SkillId, SkillInput, SkillName, SkillSource, TaskId, ToolSource,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic tooling-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, tasks: &dyn TaskRepo, repo: &dyn ToolingRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    let other = ProjectId::from_uuid(Uuid::from_u128(82));
    save_suite_project(projects, project, "ToolAlpha", "tooling-suite-a").await;
    save_suite_project(projects, other, "ToolBeta", "tooling-suite-b").await;
    servers_round_trip(repo, project, other).await;
    unique_server_names(repo, project, other).await;
    skills_list_by_scope(repo, project).await;
    task_skill_order(tasks, repo, project).await;
    delete_project_rows(projects, tasks, repo, project).await;
}

async fn servers_round_trip(repo: &dyn ToolingRepo, project: ProjectId, other: ProjectId) {
    let missing = McpServerId::from_uuid(Uuid::from_u128(90));
    assert_eq!(unwrap_ok(repo.get_server(missing).await).flatten(), None);
    assert_eq!(
        unwrap_ok(repo.list_servers(project).await)
            .unwrap_or_default()
            .len(),
        0
    );
    let Some(alpha) = must_server(1, project, "alpha") else {
        return;
    };
    let Some(beta) = must_server(2, project, "beta") else {
        return;
    };
    let Some(foreign) = must_server(3, other, "alpha") else {
        return;
    };
    for row in [&alpha, &beta, &foreign] {
        assert!(repo.save_server(row).await.is_ok());
    }
    let loaded = unwrap_ok(repo.get_server(alpha.id()).await).flatten();
    assert_eq!(
        loaded.as_ref().map(|row| row.name().as_str()),
        Some("alpha")
    );
    let listed = unwrap_ok(repo.list_servers(project).await).unwrap_or_default();
    assert_eq!(names_of_servers(&listed), vec!["alpha", "beta"]);
    assert!(repo.delete_server(alpha.id()).await.is_ok());
    assert_eq!(unwrap_ok(repo.get_server(alpha.id()).await).flatten(), None);
    assert!(repo.delete_server(alpha.id()).await.is_ok());
}

async fn unique_server_names(repo: &dyn ToolingRepo, project: ProjectId, other: ProjectId) {
    let Some(first) = must_server(10, project, "shared") else {
        return;
    };
    let Some(clash) = must_server(11, project, "shared") else {
        return;
    };
    let Some(elsewhere) = must_server(12, other, "shared") else {
        return;
    };
    assert!(repo.save_server(&first).await.is_ok());
    let err = repo.save_server(&clash).await;
    assert!(matches!(
        err,
        Err(AppError::AlreadyExists {
            entity: "mcp server",
            ..
        })
    ));
    assert!(repo.save_server(&elsewhere).await.is_ok());
}

async fn skills_list_by_scope(repo: &dyn ToolingRepo, project: ProjectId) {
    let Some(global) = must_skill(20, None, "global") else {
        return;
    };
    let Some(local) = must_skill(21, Some(project), "local") else {
        return;
    };
    assert!(repo.save_skill(&global).await.is_ok());
    assert!(repo.save_skill(&local).await.is_ok());
    let globals = unwrap_ok(repo.list_skills(None).await).unwrap_or_default();
    assert_eq!(names_of_skills(&globals), vec!["global"]);
    let locals = unwrap_ok(repo.list_skills(Some(project)).await).unwrap_or_default();
    assert_eq!(names_of_skills(&locals), vec!["local"]);
    assert!(repo.delete_skill(local.id()).await.is_ok());
    assert_eq!(unwrap_ok(repo.get_skill(local.id()).await).flatten(), None);
}

async fn task_skill_order(tasks: &dyn TaskRepo, repo: &dyn ToolingRepo, project: ProjectId) {
    let task = TaskId::from_uuid(Uuid::from_u128(85));
    let Some(entity) = todo_task(task, project, "Attach") else {
        return;
    };
    assert!(tasks.save(&entity).await.is_ok());
    let Some(first) = must_skill(30, Some(project), "one") else {
        return;
    };
    let Some(second) = must_skill(31, Some(project), "two") else {
        return;
    };
    assert!(repo.save_skill(&first).await.is_ok());
    assert!(repo.save_skill(&second).await.is_ok());
    let order = vec![second.id(), first.id()];
    assert!(repo.set_task_skills(task, order.clone()).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.task_skills(task).await).unwrap_or_default(),
        order
    );
}

async fn delete_project_rows(
    projects: &dyn ProjectRepo,
    tasks: &dyn TaskRepo,
    repo: &dyn ToolingRepo,
    project: ProjectId,
) {
    let Some(server) = must_server(40, project, "gone") else {
        return;
    };
    let Some(skill) = must_skill(41, Some(project), "gone") else {
        return;
    };
    let Some(global) = must_skill(42, None, "keep") else {
        return;
    };
    let task = TaskId::from_uuid(Uuid::from_u128(86));
    let Some(entity) = todo_task(task, project, "Gone") else {
        return;
    };
    assert!(tasks.save(&entity).await.is_ok());
    assert!(repo.save_server(&server).await.is_ok());
    assert!(repo.save_skill(&skill).await.is_ok());
    assert!(repo.save_skill(&global).await.is_ok());
    assert!(repo.set_task_skills(task, vec![skill.id()]).await.is_ok());
    assert!(projects.delete_data(project).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get_server(server.id()).await).flatten(),
        None
    );
    assert_eq!(unwrap_ok(repo.get_skill(skill.id()).await).flatten(), None);
    assert_eq!(
        unwrap_ok(repo.task_skills(task).await).unwrap_or_default(),
        Vec::<kas_domain::SkillId>::new()
    );
    assert!(
        unwrap_ok(repo.get_skill(global.id()).await)
            .flatten()
            .is_some()
    );
}

fn names_of_servers(rows: &[McpServerConfig]) -> Vec<&str> {
    rows.iter().map(|row| row.name().as_str()).collect()
}

fn names_of_skills(rows: &[Skill]) -> Vec<&str> {
    rows.iter().map(|row| row.name().as_str()).collect()
}

fn must_server(n: u128, project: ProjectId, name: &str) -> Option<McpServerConfig> {
    let input = unwrap_ok(McpServerInput::new(
        unwrap_ok(McpServerName::new(name))?,
        McpTransport::Stdio {
            command: "npx".into(),
            args: vec![],
            env: vec![],
        },
        RoleFilter::All,
    ))?;
    unwrap_ok(McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(100 + n)),
        project,
        input,
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    ))
}

fn must_skill(n: u128, project: Option<ProjectId>, name: &str) -> Option<Skill> {
    let input = unwrap_ok(SkillInput::new(
        unwrap_ok(SkillName::new(name))?,
        SkillSource::Folder {
            path: "skills".into(),
        },
        RoleFilter::All,
    ))?;
    unwrap_ok(Skill::new(
        SkillId::from_uuid(Uuid::from_u128(200 + n)),
        project,
        input,
        "desc".into(),
        true,
        "digest".into(),
    ))
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{
        FakeOnboardingRepo, FakeToolingRepo, InMemoryProjectDataLinks, InMemoryProjectRepo,
        InMemoryTaskRepo,
    };
    use std::sync::Arc;

    #[tokio::test]
    async fn fake_tooling_repo_suite() {
        let projects = InMemoryProjectRepo::new();
        let tasks = Arc::new(InMemoryTaskRepo::new());
        let tooling = Arc::new(FakeToolingRepo::new());
        projects.attach_data(InMemoryProjectDataLinks::fresh(
            Arc::clone(&tasks),
            Arc::new(FakeOnboardingRepo::new()),
            Arc::clone(&tooling),
        ));
        run(&projects, tasks.as_ref(), tooling.as_ref()).await;
    }
}
