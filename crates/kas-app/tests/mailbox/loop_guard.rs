use super::*;
use kas_app::MessageDraft;
use kas_app::testing::{FixedClock, InMemoryFeedRepo};
use kas_domain::{AgentEventKind, ToolKind};
use std::time::Duration;

const LIMIT: u32 = 4;

struct Guarded {
    fx: Fixture,
    clock: Arc<FixedClock>,
    feed: Arc<InMemoryFeedRepo>,
    service: MailboxService,
    lead: AgentId,
    worker: AgentId,
}

async fn guarded() -> Guarded {
    let mut fx = fixture();
    let clock = Arc::new(FixedClock::new(time::OffsetDateTime::UNIX_EPOCH));
    fx.deps.clock = Arc::clone(&clock) as _;
    let lead = save_agent(&fx.deps, fx.project, "lead", "lead", &idle_commands()).await;
    let worker = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    let policy = DeliveryPolicy {
        max_exchanges_without_work: LIMIT,
    };
    let service = mailbox_with_policy(&fx, policy);
    let feed = Arc::new(InMemoryFeedRepo::new());
    service.bind_feed(Arc::clone(&feed) as _);
    Guarded {
        fx,
        clock,
        feed,
        service,
        lead: lead.id(),
        worker: worker.id(),
    }
}

impl Guarded {
    /// Free mail, as `send_message` writes it.
    async fn write(&self, from: AgentId, to: AgentId, body: &str) {
        let draft = MessageDraft {
            kind: MessageKind::Note,
            subject: "subject".into(),
            body: body.into(),
            reply_to: None,
            attachments: Vec::new(),
            target: None,
        };
        self.service
            .send_draft(
                ProjectScope::Owner,
                self.fx.project,
                Sender::Agent { id: from },
                Recipient::Agent { id: to },
                draft,
            )
            .await
            .unwrap();
    }

    /// Mail the daemon sends on an agent's behalf, such as a report or a question.
    async fn post(&self, from: Sender, to: AgentId, kind: MessageKind, body: &str) {
        self.service
            .send(
                ProjectScope::Owner,
                self.fx.project,
                from,
                Recipient::Agent { id: to },
                kind,
                "subject".into(),
                body.into(),
                None,
            )
            .await
            .unwrap();
    }

    async fn ping_pong(&self, times: u32) {
        for n in 0..times {
            let (from, to) = if n % 2 == 0 {
                (self.lead, self.worker)
            } else {
                (self.worker, self.lead)
            };
            self.write(from, to, &format!("turn {n}")).await;
        }
    }

    async fn tool_call(&self, agent: AgentId, title: &str, tool_kind: ToolKind) {
        let call = AgentEventKind::ToolCall {
            call_id: "call".into(),
            title: title.into(),
            tool_kind,
            description: None,
            added: None,
            removed: None,
        };
        let at = self.fx.deps.clock.now();
        self.fx
            .deps
            .event_log
            .append(agent, at, call)
            .await
            .unwrap();
    }

    fn delivered(&self) -> usize {
        self.fx.deliverer.recorded().len()
    }

    fn pass(&self, minutes: u64) {
        self.clock.advance(Duration::from_secs(minutes * 60));
    }
}

#[tokio::test]
async fn command_results_are_never_held() {
    let guard = guarded().await;
    for n in 0..30 {
        let body = format!("result {n}");
        guard
            .post(Sender::System, guard.worker, MessageKind::Note, &body)
            .await;
    }
    assert_eq!(guard.delivered(), 30);
}

#[tokio::test]
async fn reports_and_questions_of_five_workers_are_all_delivered() {
    let guard = guarded().await;
    let mut workers = Vec::new();
    for name in ["a", "b", "c", "d", "e"] {
        let worker = save_agent(
            &guard.fx.deps,
            guard.fx.project,
            name,
            "core",
            &idle_commands(),
        )
        .await;
        workers.push(worker.id());
    }
    for n in 0..30 {
        let from = Sender::Agent { id: workers[n % 5] };
        let kind = [MessageKind::Handoff, MessageKind::Question][n % 2];
        guard.post(from, guard.lead, kind, "report").await;
    }
    assert_eq!(guard.delivered(), 30);
    assert_eq!(guard.service.held_until(guard.lead), None);
}

#[tokio::test]
async fn a_loop_is_held_noticed_once_and_released_after_the_window() {
    let guard = guarded().await;
    guard.ping_pong(LIMIT + 2).await;
    assert_eq!(guard.delivered(), LIMIT as usize);
    let hour = time::OffsetDateTime::UNIX_EPOCH + time::Duration::hours(1);
    assert_eq!(guard.service.held_until(guard.lead), Some(hour));
    assert_eq!(guard.service.held_until(guard.worker), Some(hour));

    guard.pass(59);
    guard.service.release_held().await;
    assert_eq!(guard.delivered(), LIMIT as usize);
    let notices = kas_app::FeedRepo::list(guard.feed.as_ref(), guard.fx.project, None, 10)
        .await
        .unwrap();
    assert_eq!(notices.len(), 1, "one notice per loop: {notices:?}");

    guard.pass(1);
    guard.service.release_held().await;
    assert_eq!(guard.delivered(), LIMIT as usize + 2);
    assert_eq!(guard.service.held_until(guard.lead), None);
}

#[tokio::test]
async fn work_by_either_agent_releases_the_pair() {
    for (title, tool_kind) in [
        ("Edit lib.rs", ToolKind::Edit),
        ("mcp__kas__complete_task", ToolKind::Other),
    ] {
        let guard = guarded().await;
        guard.ping_pong(LIMIT + 1).await;
        guard
            .tool_call(guard.lead, "Read lib.rs", ToolKind::Read)
            .await;
        guard.service.release_held().await;
        assert_eq!(guard.delivered(), LIMIT as usize);

        guard.tool_call(guard.worker, title, tool_kind).await;
        guard.service.release_held().await;
        assert_eq!(guard.delivered(), LIMIT as usize + 1, "{title}");
    }
}

#[tokio::test]
async fn work_during_the_exchange_starts_the_count_again() {
    let guard = guarded().await;
    guard.ping_pong(LIMIT - 1).await;
    guard
        .tool_call(guard.worker, "Edit lib.rs", ToolKind::Edit)
        .await;
    guard.ping_pong(2).await;
    assert_eq!(guard.delivered(), LIMIT as usize + 1);
}

#[tokio::test]
async fn work_after_a_long_stream_of_text_is_found() {
    let guard = guarded().await;
    guard.ping_pong(LIMIT).await;
    for _ in 0..1200 {
        let text = AgentEventKind::AssistantText {
            text: "word".into(),
        };
        let at = guard.fx.deps.clock.now();
        let log = &guard.fx.deps.event_log;
        log.append(guard.worker, at, text).await.unwrap();
    }
    guard
        .tool_call(guard.worker, "Edit lib.rs", ToolKind::Edit)
        .await;
    guard.ping_pong(1).await;
    assert_eq!(guard.delivered(), LIMIT as usize + 1);
}

#[tokio::test]
async fn a_sleeping_agent_with_held_mail_wakes_when_the_window_allows() {
    let guard = guarded().await;
    guard.ping_pong(LIMIT + 1).await;
    let mut lead = guard.fx.deps.agents.get(guard.lead).await.unwrap().unwrap();
    let mut worker = guard
        .fx
        .deps
        .agents
        .get(guard.worker)
        .await
        .unwrap()
        .unwrap();
    for agent in [&mut lead, &mut worker] {
        agent.apply(AgentCommand::Sleep).unwrap();
        guard.fx.deps.agents.save(agent).await.unwrap();
    }
    guard.pass(60);
    guard.service.release_held().await;
    assert_eq!(guard.delivered(), LIMIT as usize + 1);
}

#[tokio::test]
async fn after_a_restart_unread_mail_reaches_idle_and_sleeping_agents() {
    let fx = fixture();
    let git = tempfile::tempdir().unwrap();
    kas_app::testing::write_bare_git_dir(git.path(), "main");
    let created = kas_app::ProjectService::new(fx.deps.clone())
        .create(kas_app::testing::monogram_new_project(
            "Demo",
            git.path().to_path_buf(),
        ))
        .await
        .unwrap();
    let fx = Fixture {
        project: created.id(),
        ..fx
    };
    let mut ids = Vec::new();
    for name in ["idle", "asleep", "paused"] {
        let agent = save_agent(&fx.deps, fx.project, name, "core", &running_commands()).await;
        ids.push(agent.id());
    }
    let before = mailbox(&fx);
    for id in &ids {
        post_note(&before, &fx, *id, "subject", "unread").await;
    }
    let later: [&[AgentCommand]; 3] = [
        &[AgentCommand::TurnFinished],
        &[AgentCommand::TurnFinished, AgentCommand::Sleep],
        &[AgentCommand::Pause, AgentCommand::PauseCompleted],
    ];
    for (id, commands) in ids.iter().zip(later) {
        let mut agent = fx.deps.agents.get(*id).await.unwrap().unwrap();
        for command in commands {
            agent.apply(command.clone()).unwrap();
        }
        fx.deps.agents.save(&agent).await.unwrap();
    }

    let restarted = mailbox(&fx);
    restarted.release_held().await;
    restarted.release_held().await;
    let mut woken: Vec<AgentId> = fx.deliverer.recorded().iter().map(|sent| sent.0).collect();
    woken.sort();
    let mut expected = ids[..2].to_vec();
    expected.sort();
    assert_eq!(woken, expected);
}
