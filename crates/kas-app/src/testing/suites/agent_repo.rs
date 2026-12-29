//! Behaviour suite for [`AgentRepo`].

use crate::AppError;
use crate::ports::{AgentRepo, IdGen};
use crate::testing::SequentialIdGen;
use crate::testing::suites::helpers::{assert_not_found, unwrap_ok, worker_agent};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentName, AgentStatus, ModelChoice, ModelId, ProjectId,
    ProviderId, SessionId,
};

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
    removed_agents(repo, &ids).await;
    updates(repo, &ids).await;
}

/// An update changes the stored agent; a refused or impossible one stores nothing.
async fn updates(repo: &dyn AgentRepo, ids: &SequentialIdGen) {
    let project = ProjectId::from_uuid(ids.next_uuid());
    let id = AgentId::from_uuid(ids.next_uuid());
    let Some(agent) = worker_agent(id, project, "carol") else {
        return;
    };
    let missing = repo.update(id, Box::new(|_| Ok(()))).await;
    assert!(matches!(
        missing,
        Err(AppError::NotFound {
            entity: "agent",
            ..
        })
    ));
    assert!(repo.save(&agent).await.is_ok());

    let started = repo
        .update(id, Box::new(|agent| agent.apply(AgentCommand::Start)))
        .await;
    assert!(matches!(
        started,
        Ok(ref agent) if *agent.status() == AgentStatus::Starting
    ));
    assert_eq!(repo.get(id).await.ok().flatten(), started.ok());

    let refused = repo
        .update(
            id,
            Box::new(|agent| {
                agent.set_session(SessionId::new("half-done")?);
                agent.apply(AgentCommand::Resume)
            }),
        )
        .await;
    assert!(matches!(refused, Err(AppError::Domain(_))));
    let stored = repo.get(id).await.ok().flatten();
    assert!(stored.is_some_and(|agent| agent.session_id().is_none()));
}

/// A removed agent frees its name, leaves the list and stays readable.
async fn removed_agents(repo: &dyn AgentRepo, ids: &SequentialIdGen) {
    let project = ProjectId::from_uuid(ids.next_uuid());
    let Some(name) = unwrap_ok(AgentName::new("carol")) else {
        return;
    };
    let old_id = AgentId::from_uuid(ids.next_uuid());
    let new_id = AgentId::from_uuid(ids.next_uuid());
    let (Some(mut old), Some(new)) = (
        worker_agent(old_id, project, name.as_str()),
        worker_agent(new_id, project, name.as_str()),
    ) else {
        return;
    };
    assert!(repo.save(&old).await.is_ok());
    assert!(old.remove(time::OffsetDateTime::UNIX_EPOCH).is_ok());
    assert!(repo.save(&old).await.is_ok());
    assert!(matches!(repo.find_by_name(project, &name).await, Ok(None)));
    assert!(repo.save(&new).await.is_ok());
    assert!(repo.save(&old).await.is_ok());

    let present = repo.list_by_project(project).await;
    assert!(matches!(present, Ok(ref agents) if agents.len() == 1 && agents[0].id() == new_id));
    let all = repo.list_all_by_project(project).await;
    assert!(matches!(
        all,
        Ok(ref agents) if agents.len() == 2 && agents.iter().all(|agent| agent.name() == &name)
    ));
    assert!(matches!(
        repo.find_by_name(project, &name).await,
        Ok(Some(ref agent)) if agent.id() == new_id
    ));
    assert!(matches!(
        repo.get(old_id).await,
        Ok(Some(ref agent)) if agent.is_removed() && agent.name() == &name
    ));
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
