//! Reading tasks: the filtered list, short ids and one task.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::fixture::{create_other_project, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool};
use crate::common::seed::seed_task;
use kas_app::TaskService;
use kas_domain::{RoleName, TaskId, TaskSpec, TaskTitle};

/// The id a list line shows for the task titled `title`.
fn listed_id(list: &str, title: &str) -> String {
    list.lines()
        .find(|line| line.starts_with(&format!("{title} id=")))
        .and_then(|line| line.split("id=").nth(1))
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_else(|| panic!("`{title}` is not in:\n{list}"))
        .to_owned()
}

fn finish(id: TaskId) -> [String; 3] {
    ["start", "submit_for_review"]
        .map(|command| format!(r#"{{"task":"{id}","command":"{command}"}}"#))
        .into_iter()
        .chain([format!(
            r#"{{"task":"{id}","command":"approve","close_without_merge":true}}"#
        )])
        .collect::<Vec<_>>()
        .try_into()
        .expect("three commands")
}

#[tokio::test]
async fn the_list_shows_open_tasks_and_says_so_and_filters_them() {
    let fx = fixture("kas-mcp-task-list").await;
    seed_task(&fx, "Login page", Some(fx.worker_id)).await;
    seed_task(&fx, "Payment form", None).await;
    let finished = seed_task(&fx, "Old cleanup", None).await;
    for command in finish(finished) {
        call_coord_tool(&fx, "update_task", &command).await;
    }

    let open = call_worker_tool(&fx, "list_tasks", "{}").await;
    assert_eq!(
        open.lines().next(),
        Some("open tasks; status=all for every task")
    );
    assert!(open.contains("Login page id="), "{open}");
    assert!(open.contains("assignee=worker"), "{open}");
    assert!(!open.contains("Old cleanup"), "{open}");

    let listed = async |args: &str| call_coord_tool(&fx, "list_tasks", args).await;
    let all = listed(r#"{"status":"all"}"#).await;
    assert!(all.starts_with("all tasks\n"), "{all}");
    assert!(all.contains("Old cleanup"), "{all}");
    let done = listed(r#"{"status":"done"}"#).await;
    assert!(done.contains("Old cleanup"), "{done}");
    assert!(!done.contains("Login page"), "{done}");
    for (args, kept, dropped) in [
        (r#"{"assignee":"worker"}"#, "Login page", "Payment form"),
        (r#"{"assignee":"none"}"#, "Payment form", "Login page"),
        (r#"{"text":"PAYMENT"}"#, "Payment form", "Login page"),
    ] {
        let list = listed(args).await;
        assert!(list.contains(kept), "{args}: {list}");
        assert!(!list.contains(dropped), "{args}: {list}");
    }
    let nobody = listed(r#"{"role":"server"}"#).await;
    assert_eq!(
        nobody,
        "open tasks, role=server; status=all for every task\n(no tasks)"
    );
    let unknown = listed(r#"{"status":"waiting"}"#).await;
    assert!(unknown.contains("unknown status"), "{unknown}");
    let stranger = listed(r#"{"assignee":"nobody-here"}"#).await;
    assert!(stranger.contains("no agent"), "{stranger}");
}

#[tokio::test]
async fn pages_follow_each_other_and_listed_ids_work_in_other_tools() {
    let fx = fixture("kas-mcp-task-pages").await;
    for title in ["First", "Second", "Third"] {
        seed_task(&fx, title, None).await;
    }

    let page = call_coord_tool(&fx, "list_tasks", r#"{"limit":2}"#).await;
    assert!(page.contains("First") && page.contains("Second"), "{page}");
    assert!(!page.contains("Third"), "{page}");
    let after = page
        .lines()
        .last()
        .and_then(|line| line.strip_prefix("1 more, after="))
        .unwrap_or_else(|| panic!("{page}"));
    let args = format!(r#"{{"limit":2,"after":"{after}"}}"#);
    let rest = call_coord_tool(&fx, "list_tasks", &args).await;
    assert!(rest.contains("Third") && !rest.contains("First"), "{rest}");
    assert!(!rest.contains("more"), "{rest}");

    let short = listed_id(&page, "First");
    let edit = format!(r#"{{"task":"{short}","title":"Renamed"}}"#);
    let edited = call_coord_tool(&fx, "edit_task", &edit).await;
    assert!(edited.starts_with("edited"), "{edited}");
    let read = format!(r#"{{"task":"{short}"}}"#);
    let card = call_worker_tool(&fx, "get_task", &read).await;
    assert!(card.starts_with("Renamed\n"), "{card}");

    // The ids start alike, as ids made within a minute do: eight characters name them all.
    let vague = format!(r#"{{"task":"{}"}}"#, &short[..8]);
    let refused = call_coord_tool(&fx, "get_task", &vague).await;
    assert!(refused.contains("is not unique"), "{refused}");
    assert!(refused.contains("\"Second\""), "{refused}");
    let missing = call_coord_tool(&fx, "get_task", r#"{"task":"ffffffff"}"#).await;
    assert!(missing.contains("no task id starts with"), "{missing}");
}

#[tokio::test]
async fn a_worker_reads_any_task_of_its_project_and_no_other() {
    let fx = fixture("kas-mcp-task-read").await;
    let spec = TaskSpec {
        description: "Keep the session open.".into(),
        ..TaskSpec::default()
    };
    let tasks = TaskService::new(fx.app.deps().clone());
    let role = || RoleName::new("worker").expect("role");
    let title = |text: &str| TaskTitle::new(text).expect("title");
    let other_agents = tasks
        .create(fx.project_id, title("Someone else's"), spec.clone(), role())
        .await
        .expect("create");
    let (_git, other) = create_other_project(&fx).await;
    let foreign = tasks
        .create(other.id(), title("Elsewhere"), spec, role())
        .await
        .expect("create");

    let args = format!(r#"{{"task":"{}"}}"#, other_agents.id());
    let card = call_worker_tool(&fx, "get_task", &args).await;
    assert!(card.contains("status=todo"), "{card}");
    assert!(card.ends_with("Keep the session open."), "{card}");

    let args = format!(r#"{{"task":"{}"}}"#, foreign.id());
    let refused = call_worker_tool(&fx, "get_task", &args).await;
    assert!(refused.contains("not found"), "{refused}");
    let listed = call_worker_tool(&fx, "list_tasks", "{}").await;
    assert!(!listed.contains("Elsewhere"), "{listed}");
}

#[tokio::test]
async fn decisions_are_part_of_every_view_of_a_task() {
    let fx = fixture("kas-mcp-task-decisions").await;
    let task = seed_task(&fx, "Login", Some(fx.worker_id)).await;
    let add = format!(r#"{{"task":"{task}","text":"Use passkeys."}}"#);
    let id = format!(r#"{{"task":"{task}"}}"#);

    let added = call_coord_tool(&fx, "add_task_decision", &add).await;
    assert_eq!(added, "decision 1 added");
    let refused = call_worker_tool(&fx, "add_task_decision", &add).await;
    assert!(!refused.contains("added"), "{refused}");
    for (tool, args) in [
        ("get_task", id.as_str()),
        ("get_my_task", "{}"),
        ("get_task_context", "{}"),
    ] {
        let view = call_worker_tool(&fx, tool, args).await;
        assert!(view.contains("1. Use passkeys."), "{tool}: {view}");
    }
    call_coord_tool(
        &fx,
        "update_task",
        &format!(r#"{{"task":"{task}","command":"start"}}"#),
    )
    .await;
    call_coord_tool(
        &fx,
        "update_task",
        &format!(r#"{{"task":"{task}","command":"submit_for_review"}}"#),
    )
    .await;
    let review = call_coord_tool(&fx, "get_task_review", &id).await;
    assert!(review.contains("1. Use passkeys."), "{review}");

    let remove = format!(r#"{{"task":"{task}","number":1}}"#);
    let removed = call_coord_tool(&fx, "remove_task_decision", &remove).await;
    assert_eq!(removed, "decision 1 removed\nnone left");
    let card = call_coord_tool(&fx, "get_task", &id).await;
    assert!(!card.contains("passkeys"), "{card}");
}

#[tokio::test]
async fn links_show_on_the_task_and_together_on_both() {
    let fx = fixture("kas-mcp-task-links").await;
    let api = seed_task(&fx, "Api", None).await;
    let screen = seed_task(&fx, "Screen", None).await;
    let link = |task, other, kind: &str, remove: bool| {
        format!(r#"{{"task":"{task}","other":"{other}","kind":"{kind}","remove":{remove}}}"#)
    };
    let card = async |task| {
        let args = format!(r#"{{"task":"{task}"}}"#);
        call_worker_tool(&fx, "get_task", &args).await
    };

    for kind in ["needs", "with", "follow_up_of"] {
        let linked = call_coord_tool(&fx, "link_tasks", &link(screen, api, kind, false)).await;
        assert_eq!(linked, "linked", "{kind}");
    }
    let shown = card(screen).await;
    for heading in ["Needs: ", "Together with: ", "Follow-up of: "] {
        assert!(shown.contains(heading), "{shown}");
    }
    let other = card(api).await;
    assert!(other.contains("Together with: "), "{other}");
    assert!(other.contains("\"Screen\" (todo)"), "{other}");
    assert!(!other.contains("Needs: "), "{other}");

    let circle = call_coord_tool(&fx, "link_tasks", &link(api, screen, "needs", false)).await;
    assert!(circle.contains("circle"), "{circle}");
    let unknown = call_coord_tool(&fx, "link_tasks", &link(api, screen, "after", false)).await;
    assert!(unknown.contains("unknown kind"), "{unknown}");
    let gone = call_coord_tool(&fx, "link_tasks", &link(api, screen, "with", true)).await;
    assert_eq!(gone, "unlinked");
    assert!(!card(screen).await.contains("Together with"));

    let (_git, elsewhere) = create_other_project(&fx).await;
    let foreign = TaskService::new(fx.app.deps().clone())
        .create(
            elsewhere.id(),
            TaskTitle::new("Elsewhere").expect("title"),
            TaskSpec::default(),
            RoleName::new("worker").expect("role"),
        )
        .await
        .expect("create");
    let across = link(screen, foreign.id(), "with", false);
    let refused = call_coord_tool(&fx, "link_tasks", &across).await;
    assert!(refused.contains("not found"), "{refused}");
}
