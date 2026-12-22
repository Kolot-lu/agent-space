//! Fixture: a notify service over in-memory fakes with a recording channel.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::ports::{AutonomyRepo, QuestionRepo};
use kas_app::testing::{
    FakeQuestionRepo, FixedClock, InMemoryAutonomyRepo, RecordingEventBus, SequentialIdGen,
    rejecting_memory_deps, sample_worker,
};
use kas_app::{
    AppError, AppEvent, AppResult, Deps, MemoryNotifyPrefs, Notice, NotifyChannel, NotifyService,
};
use kas_domain::{
    AgentId, AutonomyPolicy, AutonomyState, BudgetId, BudgetPeriod, BudgetScope, BudgetStatus,
    NewQuestion, NewReport, PermissionOption, PermissionOptionKind, PermissionRequest,
    PermissionRequestId, Project, ProjectId, ProjectName, Question, QuestionId, Report, ReportId,
    ReportOutcome, RoleName, Task, TaskId, TaskSpec, TaskTitle, TokenBudget,
};
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Default)]
pub(crate) struct Recording {
    seen: Mutex<Vec<Notice>>,
}

impl Recording {
    pub(crate) fn seen(&self) -> Vec<Notice> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl NotifyChannel for Recording {
    async fn deliver(&self, notice: &Notice) -> AppResult<()> {
        self.seen.lock().unwrap().push(notice.clone());
        Ok(())
    }
}

struct Failing;

#[async_trait::async_trait]
impl NotifyChannel for Failing {
    async fn deliver(&self, _notice: &Notice) -> AppResult<()> {
        Err(AppError::Provider("channel down".into()))
    }
}

pub(crate) struct Fixture {
    pub service: Arc<NotifyService>,
    pub channel: Arc<Recording>,
    pub clock: Arc<FixedClock>,
    pub deps: Deps,
    pub project: ProjectId,
    pub agent: AgentId,
    pub task: TaskId,
    questions: Arc<FakeQuestionRepo>,
    autonomy: Arc<InMemoryAutonomyRepo>,
    prefs: Arc<MemoryNotifyPrefs>,
    counter: Mutex<u128>,
}

pub(crate) async fn fixture() -> Fixture {
    Fixture::build(false).await
}

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

impl Fixture {
    pub(crate) async fn with_failing_channel() -> Self {
        Self::build(true).await
    }

    async fn build(failing_first: bool) -> Self {
        let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
        let mut deps = rejecting_memory_deps(Arc::new(RecordingEventBus::new()));
        deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
        deps.ids = Arc::new(SequentialIdGen::new());
        let project = ProjectId::from_uuid(uuid(1));
        let agent = AgentId::from_uuid(uuid(2));
        let task = TaskId::from_uuid(uuid(3));
        deps.projects
            .save(&Project::new(
                project,
                ProjectName::new("Shop").unwrap(),
                OffsetDateTime::UNIX_EPOCH,
            ))
            .await
            .unwrap();
        deps.agents
            .save(&sample_worker(agent, project, "builder"))
            .await
            .unwrap();
        deps.tasks
            .save(&Task::new(
                task,
                project,
                TaskTitle::new("Ship the export").unwrap(),
                TaskSpec::default(),
                RoleName::new("core").unwrap(),
            ))
            .await
            .unwrap();
        let channel = Arc::new(Recording::default());
        let mut channels: Vec<Arc<dyn NotifyChannel>> = Vec::new();
        if failing_first {
            channels.push(Arc::new(Failing));
        }
        channels.push(Arc::clone(&channel) as Arc<dyn NotifyChannel>);
        let questions = Arc::new(FakeQuestionRepo::new());
        let autonomy = Arc::new(InMemoryAutonomyRepo::new());
        let prefs = Arc::new(MemoryNotifyPrefs::default());
        let service = NotifyService::load(
            deps.clone(),
            Arc::clone(&questions) as Arc<dyn QuestionRepo>,
            Arc::clone(&autonomy) as Arc<dyn AutonomyRepo>,
            Arc::clone(&prefs) as _,
            channels,
        )
        .await
        .unwrap();
        Self {
            service,
            channel,
            clock,
            deps,
            project,
            agent,
            task,
            questions,
            autonomy,
            prefs,
            counter: Mutex::new(100),
        }
    }

    fn next(&self) -> u128 {
        let mut counter = self.counter.lock().unwrap();
        *counter += 1;
        *counter
    }

    pub(crate) async fn raise(&self, event: AppEvent) -> Option<Notice> {
        self.service.raise(&event).await
    }

    pub(crate) async fn reload(&self) -> Arc<NotifyService> {
        NotifyService::load(
            self.deps.clone(),
            Arc::clone(&self.questions) as Arc<dyn QuestionRepo>,
            Arc::clone(&self.autonomy) as Arc<dyn AutonomyRepo>,
            Arc::clone(&self.prefs) as _,
            Vec::new(),
        )
        .await
        .unwrap()
    }

    pub(crate) async fn open_question(&self, text: &str) -> QuestionId {
        let id = QuestionId::from_uuid(uuid(self.next()));
        let question = Question::new(
            id,
            NewQuestion {
                project: self.project,
                task: Some(self.task),
                asker: self.agent,
                text: text.to_owned(),
                context: None,
                blocking: false,
            },
            self.deps.clock.now(),
        )
        .unwrap();
        self.questions.save(&question).await.unwrap();
        id
    }

    pub(crate) async fn escalated_question(&self, text: &str) -> QuestionId {
        let id = self.open_question(text).await;
        let mut question = self.questions.get(id).await.unwrap().unwrap();
        question.escalate(None, self.deps.clock.now()).unwrap();
        self.questions.save(&question).await.unwrap();
        id
    }

    pub(crate) fn permission(&self, title: &str, kind: PermissionOptionKind) -> PermissionRequest {
        PermissionRequest::new(
            PermissionRequestId::from_uuid(uuid(self.next())),
            self.agent,
            title.to_owned(),
            "details".to_owned(),
            vec![PermissionOption {
                id: "allow".into(),
                label: "Allow".into(),
                kind,
            }],
            self.deps.clock.now(),
        )
        .unwrap()
    }

    pub(crate) fn report(&self, outcome: ReportOutcome, id: u128) -> Report {
        Report::new(
            NewReport {
                project: self.project,
                agent: self.agent,
                task: Some(self.task),
                outcome,
                summary: format!("Result with {}", "/Users/me/secret/path"),
                files_changed: Vec::new(),
                learnings: Vec::new(),
                blockers: None,
            },
            ReportId::from_uuid(uuid(id + 5000)),
            self.deps.clock.now(),
        )
        .unwrap()
    }

    pub(crate) async fn set_autonomy(&self, state: AutonomyState) {
        self.autonomy
            .save(self.project, &AutonomyPolicy::new_default(), &state)
            .await
            .unwrap();
    }

    pub(crate) fn budget(&self, percent: u64) -> BudgetStatus {
        let budget = TokenBudget::new(
            BudgetId::from_uuid(uuid(7)),
            BudgetScope::Project(self.project),
            BudgetPeriod::Day,
            100,
        )
        .unwrap();
        BudgetStatus::new(budget, percent, OffsetDateTime::UNIX_EPOCH)
    }
}
