//! Project redaction cache, store decorators and command output masking.

use super::support::{fixture, new_secret, secret_value};
use kas_app::ports::{EventLog, FeedRepo, MemoryRepo, ReportRepo, SecretStore};
use kas_app::testing::{
    InMemoryEventLog, InMemoryFeedRepo, InMemoryMemoryRepo, InMemoryReportRepo, sample_worker,
};
use kas_app::{
    RedactingEventLog, RedactingFeedRepo, RedactingMemoryRepo, RedactingReportRepo, SecretRedaction,
};
use kas_domain::{
    AgentEventKind, AgentId, FeedEntry, FeedEntryId, FeedKind, LimitKind, MemoryKind, MemoryRecord,
    MemoryRecordId, NewRecord, NewReport, PermissionRequestId, PlanEntry, PlanEntryStatus, Report,
    ReportId, ReportOutcome, SecretScope, Sender, StopReason, TokenUsage, ToolCallStatus, ToolKind,
};
use std::sync::Arc;
use time::OffsetDateTime;

const VALUE: &str = "fake-redact-cache-value";
const MASK: &str = "‹secret:CACHE_TOKEN›";

fn bound(fx: &super::support::Fx) -> Arc<SecretRedaction> {
    super::support::bind_redaction(fx)
}

async fn plant(fx: &super::support::Fx) -> kas_domain::Secret {
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "CACHE_TOKEN"),
            secret_value(VALUE),
        )
        .await
        .expect("create")
}

async fn ready(fx: &super::support::Fx) -> Arc<SecretRedaction> {
    let redaction = bound(fx);
    plant(fx).await;
    redaction
}

async fn save_agent(fx: &super::support::Fx) -> AgentId {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let agent = sample_worker(id, fx.project, "hand");
    fx.deps.agents.save(&agent).await.expect("agent");
    id
}

#[tokio::test]
async fn cache_builds_once_rebuilds_after_change_and_skips_missing() {
    let fx = fixture().await;
    let redaction = bound(&fx);
    let first = plant(&fx).await;
    redaction.ensure(fx.project).await.expect("build");
    assert_eq!(redaction.build_count(), 1);
    redaction.ensure(fx.project).await.expect("hit");
    assert_eq!(redaction.build_count(), 1);
    plant_second(&fx).await;
    redaction.ensure(fx.project).await.expect("rebuild");
    assert_eq!(redaction.build_count(), 2);
    fx.store.delete(&first.key()).expect("drop value");
    redaction.mark_stale(fx.project);
    let redactor = redaction.ensure(fx.project).await.expect("skip missing");
    assert_eq!(redactor.redact(VALUE).as_ref(), VALUE);
    assert_eq!(redaction.build_count(), 3);
}

async fn plant_second(fx: &super::support::Fx) {
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "OTHER_TOKEN"),
            secret_value("fake-redact-other-value"),
        )
        .await
        .expect("second");
}

#[tokio::test]
async fn event_log_masks_every_text_variant() {
    let fx = fixture().await;
    let redaction = ready(&fx).await;
    let agent = save_agent(&fx).await;
    let inner = Arc::new(InMemoryEventLog::new());
    let log = RedactingEventLog::new(Arc::clone(&inner) as Arc<dyn EventLog>, redaction);
    for kind in text_kinds(VALUE) {
        log.append(agent, OffsetDateTime::UNIX_EPOCH, kind)
            .await
            .expect("append");
    }
    let stored = inner.tail(agent, 0, 32).await.expect("tail");
    let json = serde_json::to_string(&stored).expect("json");
    assert!(!json.contains(VALUE), "{json}");
    assert!(json.contains(MASK), "{json}");
    for kind in plain_kinds() {
        let saved = log
            .append(agent, OffsetDateTime::UNIX_EPOCH, kind.clone())
            .await
            .expect("plain");
        assert_eq!(saved.kind, kind);
    }
}

fn text_kinds(value: &str) -> Vec<AgentEventKind> {
    vec![
        AgentEventKind::UserMessage {
            text: format!("user {value}"),
            attachments: Vec::new(),
        },
        AgentEventKind::AssistantText {
            text: format!("assist {value}"),
        },
        AgentEventKind::Thought {
            text: format!("think {value}"),
        },
        AgentEventKind::ToolCall {
            call_id: "c1".into(),
            title: format!("run {value}"),
            tool_kind: ToolKind::Execute,
            description: Some(format!("why {value}")),
            added: None,
            removed: None,
        },
        AgentEventKind::ToolResult {
            call_id: "c1".into(),
            status: ToolCallStatus::Completed,
            output: Some(format!("out {value}")),
        },
        AgentEventKind::Plan {
            entries: vec![PlanEntry {
                content: format!("plan {value}"),
                status: PlanEntryStatus::Pending,
            }],
        },
        AgentEventKind::Error {
            message: format!("err {value}"),
        },
        AgentEventKind::LimitHit {
            kind: LimitKind::Weekly,
            resets_at: None,
            message: format!("limit {value}"),
        },
    ]
}

fn plain_kinds() -> Vec<AgentEventKind> {
    vec![
        AgentEventKind::Started,
        AgentEventKind::PermissionRequested {
            request_id: PermissionRequestId::from_uuid(uuid::Uuid::nil()),
        },
        AgentEventKind::Usage {
            usage: TokenUsage {
                input: 1,
                output: 2,
                cache_read: 0,
                cache_write: 0,
            },
        },
        AgentEventKind::TurnFinished {
            stop_reason: StopReason::EndTurn,
        },
        AgentEventKind::Exited { exit_code: Some(0) },
    ]
}

#[tokio::test]
async fn report_feed_and_memory_writes_are_masked() {
    let fx = fixture().await;
    let redaction = ready(&fx).await;
    let agent = save_agent(&fx).await;
    assert_report_masked(&fx, Arc::clone(&redaction), agent).await;
    assert_feed_masked(&fx, Arc::clone(&redaction)).await;
    assert_memory_masked(&fx, redaction).await;
}

async fn assert_report_masked(
    fx: &super::support::Fx,
    redaction: Arc<SecretRedaction>,
    agent: AgentId,
) {
    let inner = Arc::new(InMemoryReportRepo::new());
    let repo = RedactingReportRepo::new(Arc::clone(&inner) as Arc<dyn ReportRepo>, redaction);
    let report = Report::new(
        NewReport {
            project: fx.project,
            agent,
            task: None,
            outcome: ReportOutcome::Failed,
            summary: format!("done {VALUE}"),
            files_changed: vec![format!("src/{VALUE}.rs")],
            learnings: vec![format!("saw {VALUE}")],
            blockers: None,
        },
        ReportId::from_uuid(fx.deps.ids.next_uuid()),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("report");
    repo.save(&report).await.expect("save");
    let stored = inner.get(report.id()).await.expect("get").expect("row");
    let json = serde_json::to_string(&stored).expect("json");
    assert!(!json.contains(VALUE), "{json}");
    assert!(stored.summary().contains(MASK));
    assert_eq!(stored.id(), report.id());
}

async fn assert_feed_masked(fx: &super::support::Fx, redaction: Arc<SecretRedaction>) {
    let inner = Arc::new(InMemoryFeedRepo::new());
    let repo = RedactingFeedRepo::new(Arc::clone(&inner) as Arc<dyn FeedRepo>, redaction);
    let entry = FeedEntry::new(
        FeedEntryId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        OffsetDateTime::UNIX_EPOCH,
        FeedKind::Status,
        None,
        &format!("note {VALUE}"),
    )
    .expect("feed");
    repo.append(&entry).await.expect("append");
    let listed = inner.list(fx.project, None, 10).await.expect("list");
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].text().contains(VALUE));
    assert!(listed[0].text().contains(MASK));
    assert_eq!(listed[0].id(), entry.id());
}

async fn assert_memory_masked(fx: &super::support::Fx, redaction: Arc<SecretRedaction>) {
    let inner = Arc::new(InMemoryMemoryRepo::new());
    let repo = RedactingMemoryRepo::new(Arc::clone(&inner) as Arc<dyn MemoryRepo>, redaction);
    let record = MemoryRecord::new(
        MemoryRecordId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        Sender::User,
        NewRecord {
            kind: MemoryKind::Fact,
            title: format!("title {VALUE}"),
            body: format!("body {VALUE}"),
            tags: vec!["note".into()],
            links: Vec::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("record");
    repo.save(&record).await.expect("save");
    let stored = inner.get(record.id()).await.expect("get").expect("row");
    assert!(!stored.title().contains(VALUE));
    assert!(!stored.body().contains(VALUE));
    assert!(stored.title().contains(MASK));
    assert_eq!(stored.id(), record.id());
}
