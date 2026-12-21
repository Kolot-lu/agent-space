//! Primary repo, role assignment and the unflagged fallback.

use super::*;
use crate::{ProjectId, ProjectName, Repo, RepoId, RepoName, RoleName};
use time::OffsetDateTime;
use uuid::Uuid;

fn blank_project() -> Project {
    let id = ProjectId::from_uuid(Uuid::from_u128(21));
    Project::new(
        id,
        ProjectName::new("Repos").unwrap(),
        OffsetDateTime::UNIX_EPOCH,
    )
}

fn named_repo(project_id: ProjectId, id: u128, name: &str, roles: Vec<RoleName>) -> Repo {
    let repo_id = RepoId::from_uuid(Uuid::from_u128(id));
    let slug = RepoName::new(name).unwrap();
    Repo::new(
        repo_id,
        project_id,
        slug,
        crate::test_support::abs_path(name),
        String::from("trunk"),
        None,
        roles,
    )
    .unwrap()
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).unwrap()
}

#[test]
fn primary_repo_with_and_without_flag() {
    let mut project = blank_project();
    let id = project.id();
    let first = named_repo(id, 1, "backend", Vec::new());
    let second = named_repo(id, 2, "frontend", Vec::new());
    project.set_repos(vec![first, second]).unwrap();
    assert_eq!(project.primary_repo().unwrap().name().as_str(), "backend");
    project
        .set_primary_repo(RepoId::from_uuid(Uuid::from_u128(2)))
        .unwrap();
    assert_eq!(project.primary_repo().unwrap().name().as_str(), "frontend");
    assert!(project.repos()[1].is_primary());
    assert!(!project.repos()[0].is_primary());
}

#[test]
fn set_primary_repo_leaves_exactly_one() {
    let mut project = blank_project();
    let id = project.id();
    project
        .set_repos(vec![
            named_repo(id, 1, "backend", Vec::new()),
            named_repo(id, 2, "frontend", Vec::new()),
        ])
        .unwrap();
    project
        .set_primary_repo(RepoId::from_uuid(Uuid::from_u128(1)))
        .unwrap();
    project
        .set_primary_repo(RepoId::from_uuid(Uuid::from_u128(2)))
        .unwrap();
    let flagged = project
        .repos()
        .iter()
        .filter(|repo| repo.is_primary())
        .count();
    assert_eq!(flagged, 1);
    assert_eq!(project.primary_repo().unwrap().name().as_str(), "frontend");
}

#[test]
fn repos_for_role_assigned_unassigned_and_primary_first() {
    let mut project = blank_project();
    let id = project.id();
    let core = role("core");
    let ui = role("ui");
    project
        .set_repos(vec![
            named_repo(id, 1, "backend", vec![core.clone()]),
            named_repo(id, 2, "frontend", vec![ui.clone(), core.clone()]),
        ])
        .unwrap();
    project
        .set_primary_repo(RepoId::from_uuid(Uuid::from_u128(2)))
        .unwrap();
    let for_core: Vec<_> = project
        .repos_for_role(&core)
        .iter()
        .map(|repo| repo.name().as_str())
        .collect();
    assert_eq!(for_core, ["frontend", "backend"]);
    let missing = role("docs");
    let fallback: Vec<_> = project
        .repos_for_role(&missing)
        .iter()
        .map(|repo| repo.name().as_str())
        .collect();
    assert_eq!(fallback, ["frontend"]);
    assert_eq!(
        project.agent_primary_repo(&core).unwrap().name().as_str(),
        "frontend"
    );
    assert_eq!(
        project.repo_by_name("backend").unwrap().id(),
        RepoId::from_uuid(Uuid::from_u128(1))
    );
}
