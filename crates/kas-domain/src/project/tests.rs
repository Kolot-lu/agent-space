use super::*;
use crate::{DomainError, ProjectId, ProjectName, Repo, RepoId, RepoName};
use std::path::PathBuf;
use time::OffsetDateTime;
use uuid::Uuid;

fn project() -> Project {
    Project::new(
        ProjectId::from_uuid(Uuid::from_u128(10)),
        ProjectName::new("Demo").unwrap(),
        OffsetDateTime::UNIX_EPOCH,
    )
}

fn repo(project_id: ProjectId, name: &str) -> Repo {
    Repo::new(
        RepoId::from_uuid(Uuid::from_u128(1)),
        project_id,
        RepoName::new(name).unwrap(),
        PathBuf::from("/tmp/repo"),
        "main".into(),
        None,
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn set_repos_rejects_wrong_project_id() {
    let mut project = project();
    let other = ProjectId::from_uuid(Uuid::from_u128(99));
    let err = project.set_repos(vec![repo(other, "main")]).unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "repos",
            reason: "repo project_id must match project id",
        }
    );
    assert_eq!(project.repos(), &[]);
}

#[test]
fn set_repos_rejects_duplicate_names() {
    let mut project = project();
    let id = project.id();
    let err = project
        .set_repos(vec![repo(id, "main"), repo(id, "main")])
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "repos",
            reason: "repo names must be unique within a project",
        }
    );
    assert_eq!(project.repos(), &[]);
}

#[test]
fn set_repos_accepts_valid_list() {
    let mut project = project();
    let id = project.id();
    project.set_repos(vec![repo(id, "main")]).unwrap();
    assert_eq!(project.repos().len(), 1);
    assert_eq!(project.repos()[0].name().as_str(), "main");
}

#[test]
fn set_root_rejects_relative() {
    let mut project = project();
    let err = project.set_root(PathBuf::from("relative")).unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "root",
            reason: "must be an absolute path",
        }
    );
    let absolute = crate::test_support::abs_path("abs-root");
    project.set_root(absolute.clone()).unwrap();
    assert_eq!(project.root(), absolute.as_path());
}

#[test]
fn apply_patch_sets_and_clears_description() {
    let mut project = project();
    assert!(project.coordinator_can_edit_identity());
    let desc = ProjectDescription::new("hello").unwrap();
    project.apply_patch(ProjectPatch {
        name: Some(ProjectName::new("Renamed").unwrap()),
        description: Some(Some(desc.clone())),
        icon: Some(ProjectIcon::emoji("🚀", IconColor::Blue).unwrap()),
        storage_path: None,
    });
    assert_eq!(project.name().as_str(), "Renamed");
    assert_eq!(
        project.description().map(ProjectDescription::as_str),
        Some("hello")
    );
    assert!(matches!(project.icon(), ProjectIcon::Emoji { .. }));
    project.apply_patch(ProjectPatch {
        description: Some(None),
        ..ProjectPatch::default()
    });
    assert!(project.description().is_none());
    project.set_coordinator_can_edit_identity(false);
    assert!(!project.coordinator_can_edit_identity());
}

#[test]
fn old_json_without_forge_loads() {
    let mut value = serde_json::to_value(project()).unwrap();
    value.as_object_mut().unwrap().remove("forge");
    let loaded: Project = serde_json::from_value(value).unwrap();
    assert!(loaded.forge().connection().is_none());
    assert!(loaded.forge().pr_on_approve());
    assert!(loaded.forge().comments_to_fix_tasks());
}
