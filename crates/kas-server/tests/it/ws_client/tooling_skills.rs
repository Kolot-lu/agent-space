//! `/ui` skill list, add, refresh, roles, remove, and readable errors.

use super::*;
use kas_protocol::{
    Command, CommandOutput, ErrorCode, Outcome, RequestId, RoleFilterDto, SkillInputDto,
    SkillSourceDto, SkillViewDto,
};
use std::fs;
use std::path::Path;

#[tokio::test]
async fn skill_commands_round_trip_on_fakes() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("skill-crud").await;
    let project = agent.project_id.clone();
    let folder = plant(git.path(), "planning", "Break work into phases");
    add_folder(&mut ws, project.clone(), "planning", &folder, false).await;
    refresh_planning(&mut ws, project.clone(), git.path()).await;
    set_planning_roles(&mut ws, project.clone()).await;
    remove_planning(&mut ws, project).await;
    let _ = git;
}

#[tokio::test]
async fn foreign_project_skills_are_not_found() {
    let (mut ws, _harness, git, _agent) = connect_with_idle_agent("skill-scope").await;
    send_request(
        &mut ws,
        RequestId(420),
        Command::ListSkills {
            project: kas_protocol::ProjectId::new("00000000-0000-0000-0000-000000000099"),
        },
    )
    .await;
    assert_not_found(&mut ws, RequestId(420)).await;
    let _ = git;
}

#[tokio::test]
async fn skill_name_clash_and_missing_md_are_readable() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("skill-errors").await;
    let project = agent.project_id.clone();
    let folder = plant(git.path(), "planning", "Break work into phases");
    add_folder(&mut ws, project.clone(), "planning", &folder, false).await;
    send_request(
        &mut ws,
        RequestId(430),
        Command::AddSkill {
            project: project.clone(),
            input: folder_input("planning", &folder),
            global: false,
        },
    )
    .await;
    let clash = failure(&mut ws, RequestId(430)).await;
    assert_eq!(clash.code, ErrorCode::AlreadyExists);
    assert!(clash.message.contains("planning"), "{}", clash.message);

    let empty = git.path().join("empty-skill");
    fs::create_dir_all(&empty).expect("empty skill dir");
    send_request(
        &mut ws,
        RequestId(431),
        Command::AddSkill {
            project,
            input: folder_input("empty-skill", &empty.to_string_lossy()),
            global: false,
        },
    )
    .await;
    let missing = failure(&mut ws, RequestId(431)).await;
    assert_eq!(missing.code, ErrorCode::BadRequest);
    assert!(missing.message.contains("SKILL.md"), "{}", missing.message);
    let _ = git;
}

async fn add_folder(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    name: &str,
    folder: &str,
    global: bool,
) {
    send_request(
        ws,
        RequestId(401),
        Command::AddSkill {
            project: project.clone(),
            input: folder_input(name, folder),
            global,
        },
    )
    .await;
    let skill = skill_out(expect_success(ws, RequestId(401)).await);
    assert_eq!(skill.name, name);
    assert_eq!(skill.description, "Break work into phases");
    assert_eq!(skill.global, global);
    list_has(ws, project, name).await;
}

async fn refresh_planning(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    root: &Path,
) {
    write_md(
        &root.join("planning-src"),
        "planning",
        "Updated planning notes",
    );
    send_request(
        ws,
        RequestId(402),
        Command::RefreshSkill {
            project,
            name: "planning".into(),
        },
    )
    .await;
    let skill = skill_out(expect_success(ws, RequestId(402)).await);
    assert_eq!(skill.description, "Updated planning notes");
}

async fn set_planning_roles(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) {
    send_request(
        ws,
        RequestId(403),
        Command::SetSkillRoles {
            project,
            name: "planning".into(),
            roles: RoleFilterDto::Roles {
                roles: vec!["coordinator".into()],
            },
        },
    )
    .await;
    let skill = skill_out(expect_success(ws, RequestId(403)).await);
    assert_eq!(
        skill.roles,
        RoleFilterDto::Roles {
            roles: vec!["coordinator".into()]
        }
    );
}

async fn remove_planning(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(
        ws,
        RequestId(404),
        Command::RemoveSkill {
            project: project.clone(),
            name: "planning".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Done,
    } = expect_success(ws, RequestId(404)).await
    else {
        panic!("expected Done");
    };
    send_request(ws, RequestId(405), Command::ListSkills { project }).await;
    let skills = skills_out(expect_success(ws, RequestId(405)).await);
    assert!(skills.iter().all(|skill| skill.name != "planning"));
}

async fn list_has(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    name: &str,
) {
    send_request(ws, RequestId(406), Command::ListSkills { project }).await;
    let skills = skills_out(expect_success(ws, RequestId(406)).await);
    assert!(skills.iter().any(|skill| skill.name == name));
}

async fn assert_not_found(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    let error = failure(ws, id).await;
    assert_eq!(error.code, ErrorCode::NotFound);
}

async fn failure(ws: &mut kas_server::testing::WsStream, id: RequestId) -> kas_protocol::ApiError {
    let Outcome::Failure { error } = expect_success(ws, id).await else {
        panic!("expected failure");
    };
    error
}

fn skill_out(outcome: Outcome) -> SkillViewDto {
    let Outcome::Success {
        output: CommandOutput::Skill { skill },
    } = outcome
    else {
        panic!("expected Skill");
    };
    skill
}

fn skills_out(outcome: Outcome) -> Vec<SkillViewDto> {
    let Outcome::Success {
        output: CommandOutput::Skills { skills },
    } = outcome
    else {
        panic!("expected Skills");
    };
    skills
}

fn folder_input(name: &str, path: &str) -> SkillInputDto {
    SkillInputDto {
        name: name.into(),
        source: SkillSourceDto::Folder {
            path: path.to_owned(),
        },
        roles: RoleFilterDto::All,
    }
}

fn plant(root: &Path, name: &str, description: &str) -> String {
    let dir = root.join(format!("{name}-src"));
    fs::create_dir_all(&dir).expect("skill dir");
    write_md(&dir, name, description);
    dir.to_string_lossy().into_owned()
}

fn write_md(dir: &Path, name: &str, description: &str) {
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\nbody\n"),
    )
    .expect("SKILL.md");
}
