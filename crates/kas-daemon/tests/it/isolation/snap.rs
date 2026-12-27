//! Owner-side snapshot of project B, re-read after each foreign call.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::setup::World;
use kas_protocol::{ChangesetId, Command, QuestionId};

/// Comparable view of B's agents, tasks, inbox, commands, question, plan, rules, changeset.
pub(crate) async fn snapshot(world: &mut World) -> String {
    let agents = format!("{:?}", world.ui(list_agents(&world.b.project)).await);
    let tasks = format!("{:?}", world.ui(list_tasks(&world.b.project)).await);
    let messages = format!("{:?}", world.ui(list_messages(&world.b.project)).await);
    let commands = without_sampled_rss(&format!(
        "{:?}",
        world.ui(list_commands(&world.b.project)).await
    ));
    let question = format!("{:?}", world.ui(get_question(&world.question)).await);
    let plan = format!("{:?}", world.ui(plan_overview(&world.b.project)).await);
    let rules = format!("{:?}", world.ui(list_rules(&world.b.project)).await);
    let sheet = format!("{:?}", world.ui(get_changeset(world)).await);
    let perms = format!("{:?}", world.ui(list_perms(&world.b.project)).await);
    format!(
        "{agents}\n{tasks}\n{messages}\n{commands}\n{question}\n{plan}\n{rules}\n{sheet}\n{perms}"
    )
}

/// Drops the resource sampler's peak RSS: it changes while a command runs, whoever calls.
fn without_sampled_rss(text: &str) -> String {
    const KEY: &str = "peak_rss_bytes: ";
    let mut parts = text.split(KEY);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find([',', ' ']).unwrap_or(part.len());
        out.push_str(&part[end..]);
    }
    out
}

fn list_agents(project: &kas_protocol::ProjectId) -> Command {
    Command::ListAgents {
        project: project.clone(),
        include_removed: false,
    }
}

fn list_tasks(project: &kas_protocol::ProjectId) -> Command {
    Command::ListTasks {
        project: project.clone(),
    }
}

fn list_messages(project: &kas_protocol::ProjectId) -> Command {
    Command::ListMessages {
        project: project.clone(),
        limit: 50,
    }
}

fn list_commands(project: &kas_protocol::ProjectId) -> Command {
    Command::ListCommands {
        project: Some(project.clone()),
        agent: None,
        include_finished: true,
    }
}

fn get_question(id: &str) -> Command {
    Command::GetQuestion {
        id: QuestionId::new(id),
    }
}

fn plan_overview(project: &kas_protocol::ProjectId) -> Command {
    Command::GetPlanOverview {
        project_id: project.clone(),
        depth: None,
    }
}

fn list_rules(project: &kas_protocol::ProjectId) -> Command {
    Command::ListRules {
        project_id: project.clone(),
        statuses: Vec::new(),
        tag: None,
        scope: None,
    }
}

fn get_changeset(world: &World) -> Command {
    Command::GetChangeset {
        project: world.b.project.clone(),
        id: ChangesetId::new(&world.changeset),
    }
}

fn list_perms(project: &kas_protocol::ProjectId) -> Command {
    Command::ListPendingPermissions {
        project: project.clone(),
    }
}
