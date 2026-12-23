//! Behaviour suite for [`AgentRepo`].

use crate::AppError;
use crate::ports::{AgentRepo, IdGen};
use crate::testing::SequentialIdGen;
use crate::testing::suites::helpers::{assert_not_found, unwrap_ok, worker_agent};
use kas_domain::{Agent, AgentId, AgentName, ModelChoice, ModelId, ProjectId, ProviderId};

/// Runs the generic [`AgentRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn AgentRepo) {
    let ids = SequentialIdGen::new();
    let project_a = ProjectId::from_uuid(ids.next_uuid());
    let project_b = ProjectId::from_uuid(ids.next_uuid());
    let missing = AgentId::from_uuid(ids.next_uuid());

    assert!(matches!(repo.get(missing).await, Ok(None)));
    assert_not_found(&repo.delete(missing).await, "agent");

    let name_alice = unwrap_ok(AgentName::new("alice"));
    let Some(name_alice) = name_alice else {
        return;
    };
    let name_bob = unwrap_ok(AgentName::new("bob"));
    let Some(name_bob) = name_bob else {
        return;
    };

    let id_bob = AgentId::from_uuid(ids.next_uuid());
    let id_alice = AgentId::from_uuid(ids.next_uuid());
    let Some(bob) = worker_agent(id_bob, project_a, name_bob.as_str()) else {
        return;
    };
    let Some(alice) = worker_agent(id_alice, project_a, name_alice.as_str()) else {
        return;
    };

    assert!(repo.save(&bob).await.is_ok());
    assert!(repo.save(&alice).await.is_ok());

    let listed = repo.list_by_project(project_a).await;
    assert!(listed.is_ok());
    if let Ok(agents) = listed {
        assert_eq!(agents.len(), 2);
        assert_eq!(agents[0].name().as_str(), "alice");
        assert_eq!(agents[1].name().as_str(), "bob");
    }

    let found = repo.find_by_name(project_a, &name_alice).await;
    assert!(matches!(found, Ok(Some(ref agent)) if agent.id() == id_alice));

    let id_dup = AgentId::from_uuid(ids.next_uuid());
    let Some(duplicate) = worker_agent(id_dup, project_a, name_alice.as_str()) else {
        return;
    };
    assert!(matches!(
        repo.save(&duplicate).await,
        Err(AppError::AlreadyExists {
            entity: "agent",
            ..
        })
    ));

    let id_other = AgentId::from_uuid(ids.next_uuid());
    let Some(other_project) = worker_agent(id_other, project_b, name_alice.as_str()) else {
        return;
    };
    assert!(repo.save(&other_project).await.is_ok());

    let Some(provider) = unwrap_ok(ProviderId::new("cursor")) else {
        return;
    };
    let Some(model) = unwrap_ok(ModelId::new("composer")) else {
        return;
    };
    let mut updated = alice.clone();
    updated.set_model(ModelChoice {
        provider,
        model,
        reasoning_effort: None,
    });
    assert!(repo.save(&updated).await.is_ok());
    let round_trip = repo.get(id_alice).await;
    assert!(matches!(
        round_trip,
        Ok(Some(ref agent)) if agent.model().model.as_str() == "composer"
    ));

    assert!(repo.delete(id_alice).await.is_ok());
    assert!(matches!(repo.get(id_alice).await, Ok(None)));

    round_trip_workspaces(repo, &ids, project_a).await;
}

async fn round_trip_workspaces(repo: &dyn AgentRepo, ids: &SequentialIdGen, project: ProjectId) {
    use kas_domain::{AgentWorkspace, RepoId};
    use std::path::PathBuf;
    use uuid::Uuid;

    let id_in_place = AgentId::from_uuid(ids.next_uuid());
    let Some(mut in_place) = worker_agent(id_in_place, project, "inplace") else {
        return;
    };
    in_place.set_workspace(AgentWorkspace::InPlace {
        cwd: PathBuf::from("/tmp/project"),
    });
    let Some(loaded) = save_and_load(repo, &in_place, id_in_place).await else {
        return;
    };
    assert!(matches!(
        loaded.workspace(),
        Some(AgentWorkspace::InPlace { cwd }) if cwd == PathBuf::from("/tmp/project").as_path()
    ));

    let id_worktree = AgentId::from_uuid(ids.next_uuid());
    let Some(mut worktree) = worker_agent(id_worktree, project, "worktree") else {
        return;
    };
    worktree.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/tmp/wt"),
        repo: RepoId::from_uuid(Uuid::from_u128(42)),
        others: Vec::new(),
        read_only: Vec::new(),
    });
    let Some(loaded) = save_and_load(repo, &worktree, id_worktree).await else {
        return;
    };
    assert!(matches!(
        loaded.workspace(),
        Some(AgentWorkspace::Worktree { cwd, repo, .. })
            if cwd == PathBuf::from("/tmp/wt").as_path()
                && *repo == RepoId::from_uuid(Uuid::from_u128(42))
    ));
}

async fn save_and_load(repo: &dyn AgentRepo, agent: &Agent, id: AgentId) -> Option<Agent> {
    assert!(repo.save(agent).await.is_ok());
    let loaded = unwrap_ok(repo.get(id).await)?;
    assert!(loaded.is_some());
    loaded
}
