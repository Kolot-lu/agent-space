//! Skill library, launch listing, assignment and skill changesets on fakes.

use super::support::{agent_author, fixture, owner, role};
use kas_app::ports::ToolingRepo;
use kas_app::testing::create_titled_task;
use kas_app::{AppError, ProjectScope, TaskService};
use kas_domain::{ChangeKind, ItemStatus, RoleFilter, SkillInput, SkillName, SkillSource};
use std::fs;
use std::path::Path;

#[tokio::test]
async fn add_list_refresh_remove_and_launch_union() {
    let fx = fixture().await;
    let folder = skill_folder(fx.project_root(), "nsh", "Build nsh apps", "one");
    let project_skill = add(&fx, "nsh", folder, false).await;
    let global_folder = skill_folder(fx.project_root(), "docs", "Write docs", "g");
    add(&fx, "docs", global_folder, true).await;
    let listed = fx
        .tooling
        .list_skills(owner(), fx.project)
        .await
        .expect("list");
    assert!(
        listed
            .iter()
            .any(|item| item.name.as_str() == "nsh" && !item.global)
    );
    assert!(
        listed
            .iter()
            .any(|item| item.name.as_str() == "docs" && item.global)
    );
    let clash = add_err(
        &fx,
        "nsh",
        skill_folder(fx.project_root(), "nsh", "x", "z"),
        false,
    )
    .await;
    assert!(matches!(clash, AppError::AlreadyExists { .. }));
    skill_folder(fx.project_root(), "nsh", "Build nsh apps", "two");
    let refreshed = fx
        .tooling
        .refresh_skill(owner(), fx.project, &name("nsh"))
        .await
        .expect("refresh");
    assert_ne!(refreshed.digest(), project_skill.digest());
    let tasks = TaskService::new(fx.deps.clone());
    let task = create_titled_task(&tasks, fx.project, "Ship").await;
    fx.tooling
        .attach_skill(owner(), task.id(), &name("docs"))
        .await
        .expect("attach");
    let launched = fx
        .tooling
        .skills_for_launch(fx.project, &role("core"), task.id())
        .await
        .expect("launch");
    let names: Vec<_> = launched.iter().map(|item| item.name.as_str()).collect();
    assert!(names.contains(&"nsh"));
    assert!(names.contains(&"docs"));
    assert_eq!(names.iter().filter(|item| **item == "nsh").count(), 1);
    let disabled = kas_domain::Skill::new(
        project_skill.id(),
        Some(fx.project),
        skill_input("nsh", "unused".into()),
        project_skill.description().to_owned(),
        false,
        project_skill.digest().to_owned(),
    )
    .expect("disabled");
    fx.repo.save_skill(&disabled).await.expect("save");
    let after = fx
        .tooling
        .skills_for_launch(fx.project, &role("core"), task.id())
        .await
        .expect("launch");
    assert!(after.iter().all(|item| item.name.as_str() != "nsh"));
    fx.tooling
        .remove_skill(owner(), fx.project, &name("docs"), false)
        .await
        .expect("remove");
    assert_eq!(
        fx.tooling
            .task_skills(owner(), task.id())
            .await
            .expect("task skills"),
        Vec::<kas_domain::Skill>::new()
    );
    assert_eq!(
        fx.repo.list_skills(None).await.expect("globals"),
        Vec::<kas_domain::Skill>::new()
    );
}

#[tokio::test]
async fn mismatched_add_leaves_existing_skill() {
    let fx = fixture().await;
    add(
        &fx,
        "bar",
        skill_folder(fx.project_root(), "bar", "Keep me", "keep"),
        false,
    )
    .await;
    let mismatch = skill_folder(fx.project_root(), "foo-src", "Wrong", "overwrite");
    fs::write(
        Path::new(&mismatch).join("SKILL.md"),
        "---\nname: bar\ndescription: Wrong\n---\nbody\n",
    )
    .expect("md");
    let err = fx
        .tooling
        .add_skill(owner(), fx.project, skill_input("foo", mismatch), false)
        .await
        .expect_err("mismatch");
    assert!(matches!(err, AppError::Validation(_)));
    let names: Vec<_> = fx
        .tooling
        .list_skills(owner(), fx.project)
        .await
        .expect("list")
        .into_iter()
        .map(|item| item.name.as_str().to_owned())
        .collect();
    assert_eq!(names, ["bar"]);
}

#[tokio::test]
async fn get_skill_refuses_unassigned_and_foreign_project() {
    let fx = fixture().await;
    add(
        &fx,
        "secret-skill",
        skill_folder(fx.project_root(), "secret-skill", "Hidden", "h"),
        false,
    )
    .await;
    fx.tooling
        .set_skill_roles(
            owner(),
            fx.project,
            &name("secret-skill"),
            &RoleFilter::All,
            RoleFilter::Roles(vec![role("ui")]),
        )
        .await
        .expect("roles");
    let missing = fx
        .tooling
        .get_skill(owner(), fx.agent, &name("secret-skill"))
        .await
        .expect_err("unassigned");
    assert!(matches!(
        missing,
        AppError::NotFound {
            entity: "skill",
            ..
        }
    ));
    let foreign = fx
        .tooling
        .list_skills(ProjectScope::Project(fx.other), fx.project)
        .await
        .expect_err("foreign");
    assert!(matches!(foreign, AppError::NotFound { .. }));
}

#[tokio::test]
async fn agent_add_stays_pending_narrow_safe_attach_applies() {
    let fx = fixture().await;
    add(
        &fx,
        "nsh",
        skill_folder(fx.project_root(), "nsh", "Build nsh apps", "one"),
        false,
    )
    .await;
    let extra = skill_input(
        "extra",
        skill_folder(fx.project_root(), "extra", "Extra", "e"),
    );
    expect_status(
        &fx,
        "add",
        ChangeKind::AddSkill { input: extra },
        ItemStatus::Pending,
    )
    .await;
    expect_status(
        &fx,
        "narrow",
        ChangeKind::SetSkillRoles {
            name: name("nsh"),
            from: RoleFilter::All,
            roles: RoleFilter::Roles(vec![role("core")]),
        },
        ItemStatus::Applied,
    )
    .await;
    expect_status(
        &fx,
        "wide",
        ChangeKind::SetSkillRoles {
            name: name("nsh"),
            from: RoleFilter::Roles(vec![role("core")]),
            roles: RoleFilter::All,
        },
        ItemStatus::Pending,
    )
    .await;
    let tasks = TaskService::new(fx.deps.clone());
    let task = create_titled_task(&tasks, fx.project, "Ship").await;
    expect_status(
        &fx,
        "attach",
        ChangeKind::AttachSkill {
            task: task.id(),
            skill: name("nsh"),
        },
        ItemStatus::Applied,
    )
    .await;
}

async fn expect_status(
    fx: &super::support::Fx,
    reason: &str,
    kind: ChangeKind,
    status: ItemStatus,
) {
    let sheet = fx
        .changesets
        .propose(fx.project, agent_author(fx), reason.into(), vec![kind])
        .await
        .expect("propose");
    assert_eq!(sheet.items()[0].status(), &status);
}

async fn add(
    fx: &super::support::Fx,
    skill: &str,
    folder: String,
    global: bool,
) -> kas_domain::Skill {
    fx.tooling
        .add_skill(owner(), fx.project, skill_input(skill, folder), global)
        .await
        .expect("add")
}

async fn add_err(fx: &super::support::Fx, skill: &str, folder: String, global: bool) -> AppError {
    fx.tooling
        .add_skill(owner(), fx.project, skill_input(skill, folder), global)
        .await
        .expect_err("clash")
}

fn skill_input(skill: &str, folder: String) -> SkillInput {
    SkillInput::new(
        name(skill),
        SkillSource::Folder { path: folder },
        RoleFilter::All,
    )
    .expect("input")
}

fn skill_folder(root: &Path, name: &str, description: &str, note: &str) -> String {
    let dir = root.join("src").join(name);
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\nbody\n"),
    )
    .expect("md");
    fs::write(dir.join("note.txt"), note).expect("note");
    dir.to_string_lossy().into_owned()
}

fn name(value: &str) -> SkillName {
    SkillName::new(value).expect("name")
}
