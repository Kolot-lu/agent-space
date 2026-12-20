use super::*;
use kas_app::ports::{MemoryRepo, RuleRepo};
use kas_app::testing::{FakeRuleRepo, MemoryFakes};
use kas_app::{ProjectScope, RuleFilter, RulesService};
use kas_domain::{RecordStatus, RuleSource};

const COMMENT: &str = "Always add a regression test for the failing path.";

#[tokio::test]
async fn send_back_proposes_when_a_similar_comment_repeats_on_another_task() {
    let (fx, worker) = ready().await;
    let (review, rules) = review_with_rules(&fx);
    let first = task_in_review_titled(&fx, "Say \"hello\"", Some(worker))
        .await
        .id();
    review
        .send_back(ProjectScope::Owner, first, COMMENT.into())
        .await
        .expect("first send_back");
    let second = task_in_review_titled(&fx, "Other work", Some(worker))
        .await
        .id();
    let updated = review
        .send_back(ProjectScope::Owner, second, COMMENT.into())
        .await
        .expect("second send_back");
    assert_eq!(updated.status(), &TaskStatus::InProgress);
    let proposed = proposed_rules(&rules, fx.project).await;
    assert_eq!(proposed.len(), 1);
    assert_eq!(proposed[0].meta.source(), RuleSource::Correction);
    let body = proposed[0].record.body();
    assert!(
        body.contains("\"Other work\"") && body.contains("\"Say \"hello\"\""),
        "{body}"
    );
}

#[tokio::test]
async fn send_back_succeeds_when_note_correction_fails() {
    let (fx, worker) = ready().await;
    let task = task_in_review(&fx, Some(worker)).await;
    let mut deps = fx.deps.clone();
    deps.messages = Arc::new(ListFailingMessages {
        inner: Arc::clone(&fx.deps.messages),
    });
    let review =
        ReviewService::new(deps.clone(), mailbox_on(deps.clone())).with_rules(rules_on(deps));
    let updated = review
        .send_back(ProjectScope::Owner, task.id(), COMMENT.into())
        .await
        .expect("send_back");
    assert_eq!(updated.status(), &TaskStatus::InProgress);
}

#[tokio::test]
async fn send_back_without_rules_does_not_propose() {
    let (fx, worker) = ready().await;
    for title in ["Alpha", "Beta"] {
        let task = task_in_review_titled(&fx, title, Some(worker)).await;
        fx.review
            .send_back(ProjectScope::Owner, task.id(), COMMENT.into())
            .await
            .expect("send_back");
    }
    assert_eq!(question_messages(&fx).await, 0);
}

async fn ready() -> (Fixture, AgentId) {
    let fx = fixture().await;
    let _coord = seed_coord(&fx).await;
    let worker = seed_agent(&fx, "worker", AgentKind::Worker, None).await;
    (fx, worker.id())
}

fn review_with_rules(fx: &Fixture) -> (Arc<ReviewService>, Arc<RulesService>) {
    let rules = rules_on(fx.deps.clone());
    (Arc::clone(&fx.review).with_rules(Arc::clone(&rules)), rules)
}

fn rules_on(deps: Deps) -> Arc<RulesService> {
    let fakes = MemoryFakes::new();
    let records = Arc::clone(&fakes.records) as Arc<dyn MemoryRepo>;
    Arc::new(RulesService::new(
        deps,
        fakes.deps(),
        Arc::new(FakeRuleRepo::new(records)) as Arc<dyn RuleRepo>,
    ))
}

fn mailbox_on(deps: Deps) -> Arc<MailboxService> {
    Arc::new(MailboxService::new(
        deps,
        Arc::new(NoopDeliverer) as Arc<dyn kas_app::MessageDeliverer>,
    ))
}

async fn proposed_rules(rules: &RulesService, project: ProjectId) -> Vec<kas_app::RuleView> {
    rules
        .list(
            project,
            RuleFilter {
                statuses: vec![RecordStatus::Proposed],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("list")
}

async fn question_messages(fx: &Fixture) -> usize {
    fx.mailbox
        .list_by_project(fx.project, 50)
        .await
        .expect("messages")
        .iter()
        .filter(|message| message.kind() == kas_domain::MessageKind::Question)
        .count()
}

struct ListFailingMessages {
    inner: Arc<dyn MessageRepo>,
}

#[async_trait::async_trait]
impl MessageRepo for ListFailingMessages {
    async fn get(&self, id: MessageId) -> AppResult<Option<Message>> {
        self.inner.get(id).await
    }

    async fn save(&self, message: &Message) -> AppResult<()> {
        self.inner.save(message).await
    }

    async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>> {
        self.inner.inbox(agent, unread_only).await
    }

    async fn list_by_project(&self, _project: ProjectId, _limit: usize) -> AppResult<Vec<Message>> {
        Err(AppError::Storage("forced correction scan failure".into()))
    }
}
