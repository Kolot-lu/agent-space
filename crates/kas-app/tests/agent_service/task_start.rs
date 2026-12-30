//! A turn begun by a message about a task moves that todo task to in progress.

use super::*;
use kas_app::TaskService;
use kas_app::testing::{assign_and_start, create_titled_task};
use kas_domain::{Task, TaskId, TaskStatus};

struct Setup {
    _git: tempfile::TempDir,
    fx: Fixture,
    service: AgentService,
    tasks: TaskService,
    project: kas_domain::ProjectId,
    agent: Agent,
}

async fn setup() -> Setup {
    let fx = fixture();
    let (git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let tasks = TaskService::new(fx.deps.clone());
    Setup {
        _git: git,
        fx,
        service,
        tasks,
        project: project.id(),
        agent,
    }
}

impl Setup {
    async fn todo(&self, title: &str) -> Task {
        let task = create_titled_task(&self.tasks, self.project, title).await;
        self.tasks
            .assign(ProjectScope::Owner, task.id(), Some(self.agent.id()))
            .await
            .unwrap()
    }

    async fn status(&self, id: TaskId) -> TaskStatus {
        self.tasks
            .get(ProjectScope::Owner, id)
            .await
            .unwrap()
            .status()
            .clone()
    }

    async fn tell(&self, body: String) {
        self.service
            .deliver_inbox_prompt(self.agent.id(), body)
            .await
            .unwrap();
    }

    fn saved(&self, id: TaskId) -> usize {
        self.fx
            .bus
            .published()
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    AppEvent::TaskSaved { task }
                        if task.id() == id && *task.status() == TaskStatus::InProgress
                )
            })
            .count()
    }
}

#[tokio::test]
async fn a_message_about_the_task_starts_it_once() {
    let t = setup().await;
    let task = t.todo("Fix the thing").await;

    t.tell(format!(
        "Task context for Fix the thing\n[task:{}]",
        task.id()
    ))
    .await;
    assert_eq!(t.status(task.id()).await, TaskStatus::InProgress);
    assert_eq!(t.saved(task.id()), 1, "the board hears of it once");

    t.tell(format!("another word on [task:{}]", task.id()))
        .await;
    assert_eq!(t.saved(task.id()), 1, "already started: no second event");
}

#[tokio::test]
async fn a_message_that_names_no_task_starts_nothing() {
    let t = setup().await;
    let task = t.todo("Waiting").await;

    t.tell("hello, nothing about a task".into()).await;

    assert_eq!(t.status(task.id()).await, TaskStatus::Todo);
}

#[tokio::test]
async fn only_the_named_task_of_two_starts() {
    let t = setup().await;
    let first = t.todo("First").await;
    let second = t.todo("Second").await;

    t.tell(format!("about {}", second.id())).await;

    assert_eq!(t.status(second.id()).await, TaskStatus::InProgress);
    assert_eq!(t.status(first.id()).await, TaskStatus::Todo);
}

#[tokio::test]
async fn a_message_naming_two_tasks_starts_neither() {
    let t = setup().await;
    let first = t.todo("First").await;
    let second = t.todo("Second").await;

    t.tell(format!("about {} and {}", first.id(), second.id()))
        .await;

    assert_eq!(t.status(first.id()).await, TaskStatus::Todo);
    assert_eq!(t.status(second.id()).await, TaskStatus::Todo);
}

#[tokio::test]
async fn no_move_while_the_agent_works_on_another_task() {
    let t = setup().await;
    let busy = create_titled_task(&t.tasks, t.project, "Busy").await;
    assign_and_start(&t.tasks, busy.clone(), t.agent.id()).await;
    let next = t.todo("Next").await;

    t.tell(format!("about {}", next.id())).await;

    assert_eq!(t.status(next.id()).await, TaskStatus::Todo);
    assert_eq!(t.status(busy.id()).await, TaskStatus::InProgress);
}

#[tokio::test]
async fn a_task_of_another_agent_is_not_started() {
    let t = setup().await;
    let other =
        kas_app::testing::save_named_agent(&t.fx.deps, t.project, "other", AgentKind::Worker).await;
    let theirs = create_titled_task(&t.tasks, t.project, "Theirs").await;
    t.tasks
        .assign(ProjectScope::Owner, theirs.id(), Some(other))
        .await
        .unwrap();

    t.tell(format!("about {}", theirs.id())).await;

    assert_eq!(t.status(theirs.id()).await, TaskStatus::Todo);
}

#[tokio::test]
async fn start_current_moves_only_an_unambiguous_todo_task() {
    let t = setup().await;
    let first = t.todo("First").await;
    let agent = t.agent.id();

    let moved = t.tasks.start_current(t.project, agent).await.unwrap();
    assert_eq!(moved.map(|task| task.id()), Some(first.id()));
    assert_eq!(t.status(first.id()).await, TaskStatus::InProgress);
    assert_eq!(
        t.tasks.start_current(t.project, agent).await.unwrap(),
        None,
        "started once"
    );

    let t = setup().await;
    t.todo("A").await;
    t.todo("B").await;
    assert_eq!(
        t.tasks
            .start_current(t.project, t.agent.id())
            .await
            .unwrap(),
        None,
        "two todo tasks: the agent must name one"
    );
}
