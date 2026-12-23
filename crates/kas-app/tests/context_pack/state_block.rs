//! `ContextService::state_block`: sections, skipped sections and the byte budget.

use super::support::{PackFx, create_task, link_plan, pack_fx, save_node, spec_with_files};
use kas_app::ProjectScope;
use kas_app::ports::{PlanRepo, QuestionRepo, ReportRepo};
use kas_app::services::{ContextService, STATE_BUDGET};
use kas_app::testing::{FakeQuestionRepo, FakeWorkspace, InMemoryReportRepo, sample_model};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, NewQuestion, NewReport, PermissionMode,
    Question, QuestionId, Report, ReportId, ReportOutcome, RoleName, Task, TaskCommand,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;

struct StateFx {
    fx: PackFx,
    context: ContextService,
    reports: Arc<InMemoryReportRepo>,
    questions: Arc<FakeQuestionRepo>,
    workspace: Arc<FakeWorkspace>,
}

async fn state_fx() -> StateFx {
    let mut fx = pack_fx().await;
    let workspace = Arc::new(FakeWorkspace::new(PathBuf::from("state-wt")));
    fx.deps.workspace = Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>;
    let reports = Arc::new(InMemoryReportRepo::new());
    let questions = Arc::new(FakeQuestionRepo::new());
    let context = ContextService::new(fx.deps.clone(), Arc::clone(&fx.memory))
        .with_plans(Arc::clone(&fx.plans) as Arc<dyn PlanRepo>)
        .with_reports(Arc::clone(&reports) as Arc<dyn ReportRepo>)
        .with_questions(Arc::clone(&questions) as Arc<dyn QuestionRepo>);
    StateFx {
        fx,
        context,
        reports,
        questions,
        workspace,
    }
}

async fn worker(state: &StateFx, with_worktree: bool) -> Agent {
    let fx = &state.fx;
    let mut agent = Agent::new(
        AgentId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        AgentName::new("state-worker").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    if with_worktree {
        let project = fx
            .deps
            .projects
            .get(fx.project)
            .await
            .expect("get")
            .expect("p");
        agent.set_workspace(AgentWorkspace::Worktree {
            cwd: PathBuf::from("/state-wt"),
            repo: project.primary_repo().expect("repo").id(),
            others: Vec::new(),
            read_only: Vec::new(),
        });
    }
    fx.deps.agents.save(&agent).await.expect("agent");
    agent
}

async fn started(
    state: &StateFx,
    title: &str,
    agent: AgentId,
    node: Option<kas_domain::PlanNodeId>,
) -> Task {
    let fx = &state.fx;
    let mut task = create_task(fx, title, spec_with_files(&[])).await;
    if let Some(node) = node {
        task = link_plan(fx, task, vec![node], None).await;
    }
    fx.tasks
        .assign(ProjectScope::Owner, task.id(), Some(agent))
        .await
        .expect("assign");
    fx.tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start")
}

async fn report(state: &StateFx, agent: AgentId, task: &Task, summary: &str) {
    let id = ReportId::from_uuid(state.fx.deps.ids.next_uuid());
    let input = NewReport {
        project: state.fx.project,
        agent,
        task: Some(task.id()),
        outcome: ReportOutcome::Completed,
        summary: summary.to_owned(),
        files_changed: Vec::new(),
        learnings: Vec::new(),
        blockers: None,
    };
    let saved = Report::new(input, id, OffsetDateTime::UNIX_EPOCH).expect("report");
    state.reports.save(&saved).await.expect("save report");
}

async fn question(state: &StateFx, agent: AgentId, task: &Task, text: &str) {
    let id = QuestionId::from_uuid(state.fx.deps.ids.next_uuid());
    let input = NewQuestion {
        project: state.fx.project,
        task: Some(task.id()),
        asker: agent,
        text: text.to_owned(),
        context: None,
        blocking: false,
    };
    let saved = Question::new(id, input, OffsetDateTime::UNIX_EPOCH).expect("question");
    state.questions.save(&saved).await.expect("save question");
}

#[tokio::test]
async fn every_section_is_present_and_in_order() {
    let state = state_fx().await;
    let agent = worker(&state, true).await;
    let node = save_node(
        &state.fx,
        state.fx.project,
        "Login form",
        "collect credentials",
    )
    .await;
    let task = started(&state, "Sign-in flow", agent.id(), Some(node.id())).await;
    for text in ["first", "second", "third", "fourth"] {
        report(&state, agent.id(), &task, &format!("decided {text}")).await;
    }
    question(&state, agent.id(), &task, "Which token store?").await;
    state
        .workspace
        .set_changed_paths(PathBuf::from("/state-wt"), vec!["src/auth.rs".into()]);
    let block = state.context.state_block(agent.id()).await.expect("block");
    assert!(block.len() <= STATE_BUDGET, "{block}");
    let marks = [
        "Sign-in flow",
        "Plan step:",
        "Login form",
        "Last decisions:",
        "decided fourth",
        "Open questions:",
        "Which token store?",
        "Files touched:",
        "main:src/auth.rs",
        "get_task_context",
    ];
    let mut at = 0;
    for mark in marks {
        let found = block[at..]
            .find(mark)
            .unwrap_or_else(|| panic!("{mark} in {block}"));
        at += found;
    }
    assert!(!block.contains("decided first"), "only the last 3: {block}");
}

#[tokio::test]
async fn empty_sections_are_skipped() {
    let state = state_fx().await;
    let agent = worker(&state, false).await;
    started(&state, "Quiet task", agent.id(), None).await;
    let block = state.context.state_block(agent.id()).await.expect("block");
    assert!(block.contains("Quiet task"), "{block}");
    for title in [
        "Plan step:",
        "Last decisions:",
        "Open questions:",
        "Files touched:",
    ] {
        assert!(!block.contains(title), "{title} in {block}");
    }
}

#[tokio::test]
async fn agent_without_unfinished_task_gets_no_block() {
    let state = state_fx().await;
    let agent = worker(&state, false).await;
    assert_eq!(
        state.context.state_block(agent.id()).await.expect("block"),
        ""
    );
}

#[tokio::test]
async fn budget_holds_for_long_multibyte_text_and_keeps_the_pointer() {
    let state = state_fx().await;
    let agent = worker(&state, true).await;
    let long = "ж".repeat(900);
    let title = "ж".repeat(110);
    let node = save_node(&state.fx, state.fx.project, &title, &long).await;
    let task = started(&state, &title, agent.id(), Some(node.id())).await;
    for _ in 0..3 {
        report(&state, agent.id(), &task, &long).await;
        question(&state, agent.id(), &task, &long).await;
    }
    let paths = (0..40).map(|n| format!("src/модуль/файл_{n}.rs")).collect();
    state
        .workspace
        .set_changed_paths(PathBuf::from("/state-wt"), paths);
    let block = state.context.state_block(agent.id()).await.expect("block");
    assert!(block.len() <= STATE_BUDGET, "{} bytes", block.len());
    assert!(
        block.contains("…"),
        "cut items end with an ellipsis: {block}"
    );
    let pointer = format!("get_task_context(\"{}\")", task.id());
    assert!(block.contains(&pointer), "{block}");
}
