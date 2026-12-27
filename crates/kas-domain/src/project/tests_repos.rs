//! Primary repo, role assignment and the unflagged fallback.

use super::*;
use crate::{ProjectId, ProjectName, Repo, RepoAccess, RepoId, RepoName, RoleName};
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

#[test]
fn read_repos_exclude_assigned_and_primary_fallback() {
    let mut project = blank_project();
    let id = project.id();
    let ui = role("ui");
    let mut backend = named_repo(id, 1, "backend", Vec::new());
    backend.set_access(&ui, RepoAccess::Read);
    let mut shared = named_repo(id, 2, "shared", Vec::new());
    shared.set_access(&ui, RepoAccess::Read);
    let frontend = named_repo(id, 3, "frontend", vec![ui.clone()]);
    project.set_repos(vec![backend, shared, frontend]).unwrap();
    let names: Vec<_> = project
        .read_repos_for_role(&ui)
        .iter()
        .map(|repo| repo.name().as_str().to_owned())
        .collect();
    assert_eq!(names, ["backend", "shared"]);
    // A role nobody configured still gets the primary repo.
    let docs = role("docs");
    assert_eq!(project.repos_for_role(&docs).len(), 1);
}

fn names(repos: &[&Repo]) -> Vec<String> {
    repos
        .iter()
        .map(|repo| repo.name().as_str().to_owned())
        .collect()
}

#[test]
fn one_repo_gives_each_choice_what_it_says() {
    let ui = role("ui");
    for (choice, written, read) in [
        (None, 1, 0),
        (Some(RepoAccess::Write), 1, 0),
        (Some(RepoAccess::Read), 0, 1),
        (Some(RepoAccess::None), 0, 0),
    ] {
        let mut project = blank_project();
        let mut repo = named_repo(project.id(), 1, "app", Vec::new());
        if let Some(access) = choice {
            repo.set_access(&ui, access);
        }
        project.set_repos(vec![repo]).unwrap();
        assert_eq!(project.repos_for_role(&ui).len(), written, "{choice:?}");
        assert_eq!(project.read_repos_for_role(&ui).len(), read, "{choice:?}");
    }
}

#[test]
fn read_on_the_primary_stays_read_next_to_a_written_repo() {
    let mut project = blank_project();
    let ui = role("ui");
    let mut backend = named_repo(project.id(), 1, "backend", Vec::new());
    backend.set_access(&ui, RepoAccess::Read);
    let frontend = named_repo(project.id(), 2, "frontend", vec![ui.clone()]);
    project.set_repos(vec![backend, frontend]).unwrap();
    assert_eq!(names(&project.repos_for_role(&ui)), ["frontend"]);
    assert_eq!(names(&project.read_repos_for_role(&ui)), ["backend"]);
}

#[test]
fn a_project_stored_without_refusals_has_no_choice_made() {
    let mut project = blank_project();
    let repo = named_repo(project.id(), 1, "app", vec![role("core")]);
    let mut stored = serde_json::to_value(repo).unwrap();
    stored.as_object_mut().unwrap().remove("denied");
    let loaded: Repo = serde_json::from_value(stored).unwrap();
    assert_eq!(loaded.chosen_access(&role("ui")), None);
    project.set_repos(vec![loaded]).unwrap();
    assert_eq!(project.repos_for_role(&role("ui")).len(), 1);
}
