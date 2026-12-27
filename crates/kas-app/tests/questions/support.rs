//! Fixture for question-service tests.

use kas_app::ports::{MemoryRepo, QuestionRepo, RuleRepo};
use kas_app::services::{MemoryService, RulesService};
use kas_app::testing::{
    FakeQuestionRepo, FakeRuleRepo, FixedClock, InMemoryFeedRepo, MemoryFakes, RecordingDeliverer,
    monogram_new_project, save_named_agent, write_bare_git_dir,
};
use kas_app::{
    BroadcastEventBus, Clock, Deps, EventBus, MailboxService, ProjectService, QuestionPolicy,
    QuestionService,
};
use kas_domain::{AgentId, AgentKind, Message, MessageKind, ProjectId};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

pub(crate) struct Fx {
    pub deps: Deps,
    pub clock: Arc<FixedClock>,
    pub feed: Arc<InMemoryFeedRepo>,
    pub memory: Arc<MemoryService>,
    pub rules: Arc<RulesService>,
    pub service: Arc<QuestionService>,
    pub project: ProjectId,
    pub coordinator: AgentId,
    pub worker: AgentId,
    pub other: AgentId,
    pub questions: Arc<dyn QuestionRepo>,
    pub deliverer: Arc<RecordingDeliverer>,
    mailbox: Arc<MailboxService>,
    _git: tempfile::TempDir,
}

impl Fx {
    /// A second service on the same stores, as after a daemon restart.
    pub(crate) fn restart(&self) -> Arc<QuestionService> {
        QuestionService::new(
            self.deps.clone(),
            Arc::clone(&self.questions),
            Arc::clone(&self.feed) as Arc<dyn kas_app::ports::FeedRepo>,
            Arc::clone(&self.mailbox),
            Arc::clone(&self.memory),
            Arc::clone(&self.rules),
        )
    }
}

pub(crate) async fn fx() -> Fx {
    fx_with(QuestionPolicy {
        wait: Duration::from_millis(80),
        ..QuestionPolicy::default()
    })
    .await
}

pub(crate) async fn fx_with(policy: QuestionPolicy) -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let bus: Arc<dyn EventBus> = BroadcastEventBus::shared(64);
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let mut deps = kas_app::testing::rejecting_memory_deps(Arc::clone(&bus));
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("AskSvc", git.path().to_path_buf()))
        .await
        .expect("project")
        .id();
    let coordinator = save_named_agent(&deps, project, "lead", AgentKind::Coordinator).await;
    let worker = save_named_agent(&deps, project, "worker", AgentKind::Worker).await;
    let other = save_named_agent(&deps, project, "other", AgentKind::Worker).await;
    let questions: Arc<dyn QuestionRepo> = Arc::new(FakeQuestionRepo::new());
    let feed = Arc::new(InMemoryFeedRepo::new());
    let deliverer = Arc::new(RecordingDeliverer::new());
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::clone(&deliverer) as Arc<dyn kas_app::ports::MessageDeliverer>,
    ));
    let fakes = MemoryFakes::new();
    let records = Arc::clone(&fakes.records) as Arc<dyn MemoryRepo>;
    let memory = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
    let rule_rows = FakeRuleRepo::new(records);
    let rules = Arc::new(RulesService::new(
        deps.clone(),
        fakes.deps(),
        Arc::new(rule_rows) as Arc<dyn RuleRepo>,
    ));
    let service = QuestionService::with_policy(
        deps.clone(),
        Arc::clone(&questions),
        Arc::clone(&feed) as Arc<dyn kas_app::ports::FeedRepo>,
        Arc::clone(&mailbox),
        Arc::clone(&memory),
        Arc::clone(&rules),
        policy,
    );
    tokio::task::yield_now().await;
    Fx {
        deps,
        clock,
        feed,
        memory,
        rules,
        service,
        project,
        coordinator,
        worker,
        other,
        questions,
        deliverer,
        mailbox,
        _git: git,
    }
}

pub(crate) async fn inbox_kinds(fx: &Fx, agent: AgentId) -> Vec<MessageKind> {
    fx.deps
        .messages
        .inbox(agent, false)
        .await
        .expect("inbox")
        .into_iter()
        .map(|message: Message| message.kind())
        .collect()
}

pub(crate) fn filed_id(result: kas_app::AskResult) -> kas_domain::QuestionId {
    match result {
        kas_app::AskResult::Filed { id, .. } => id,
        other => panic!("expected filed, got {other:?}"),
    }
}
