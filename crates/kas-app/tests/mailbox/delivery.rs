use super::*;

#[tokio::test]
async fn idle_delivers_immediately() {
    let fx = fixture();
    let (agent, service) = idle_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "hello", "please read").await;
    let messages = service.inbox(agent.id(), false).await.unwrap();
    assert_eq!(messages.len(), 1);
    assert_one_delivery_to(&fx, agent.id());
    let recorded = fx.deliverer.recorded();
    assert!(recorded[0].1.contains("hello"));
    assert!(recorded[0].1.contains("please read"));
}

#[tokio::test]
async fn running_waits_until_turn_finished() {
    let fx = fixture();
    let (agent, service) = running_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "later", "wait for turn").await;
    assert_eq!(fx.deliverer.recorded().len(), 0);
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_one_delivery_to(&fx, agent.id());
}

#[tokio::test]
async fn paused_holds() {
    let fx = fixture();
    let agent = save_agent(&fx.deps, fx.project, "worker", "core", &paused_commands()).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "hold", "stay in inbox").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_eq!(fx.deliverer.recorded().len(), 0);
    let inbox = service.inbox(agent.id(), true).await.unwrap();
    assert_eq!(inbox.len(), 1);
}

#[tokio::test]
async fn delivered_messages_are_marked_read_once() {
    let fx = fixture();
    let (agent, service) = running_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "once", "deliver me").await;
    assert_eq!(fx.deliverer.recorded().len(), 0);
    service.on_turn_finished(agent.id()).await.unwrap();
    service.on_turn_finished(agent.id()).await.unwrap();
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_inbox_cleared_after_delivery(&fx, &service, agent.id()).await;
}

#[tokio::test]
async fn each_turn_delivers_only_new_unread_notes() {
    let fx = fixture();
    let (agent, service) = running_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "first", "note-a").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    post_note(&service, &fx, agent.id(), "second", "note-b").await;
    service.on_turn_finished(agent.id()).await.unwrap();
    let recorded = fx.deliverer.recorded();
    assert_eq!(recorded.len(), 2);
    assert!(recorded[0].1.contains("note-a"));
    assert!(!recorded[0].1.contains("note-b"));
    assert!(recorded[1].1.contains("note-b"));
    assert!(!recorded[1].1.contains("note-a"));
}

#[tokio::test]
async fn failed_delivery_leaves_message_unread_for_retry() {
    let fx = fixture();
    let (agent, service) = running_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "retry", "keep unread").await;
    fx.deliverer.fail_next();
    let err = service
        .on_turn_finished(agent.id())
        .await
        .expect_err("delivery must fail");
    assert!(matches!(err, kas_app::AppError::Runtime(_)));
    assert_eq!(fx.deliverer.recorded().len(), 0);
    assert_eq!(service.inbox(agent.id(), true).await.unwrap().len(), 1);
    service.on_turn_finished(agent.id()).await.unwrap();
    assert_inbox_cleared_after_delivery(&fx, &service, agent.id()).await;
}

#[tokio::test]
async fn asleep_delivers_immediately_to_wake_it() {
    let fx = fixture();
    let mut commands = idle_commands();
    commands.push(AgentCommand::Sleep);
    let agent = save_agent(&fx.deps, fx.project, "sleeper", "core", &commands).await;
    let service = mailbox(&fx);
    post_note(&service, &fx, agent.id(), "wake", "new work").await;
    assert_one_delivery_to(&fx, agent.id());
}

#[tokio::test]
async fn deliver_pending_sends_unread_notes_to_an_idle_agent() {
    let fx = fixture();
    let (agent, service) = running_worker(&fx).await;
    post_note(&service, &fx, agent.id(), "queued", "after wake").await;
    let mut idle = fx.deps.agents.get(agent.id()).await.unwrap().unwrap();
    idle.apply(AgentCommand::TurnFinished).unwrap();
    fx.deps.agents.save(&idle).await.unwrap();
    service.deliver_pending(agent.id()).await.unwrap();
    assert_one_delivery_to(&fx, agent.id());
}

#[tokio::test]
async fn a_system_note_wakes_only_on_request_and_a_stopped_agent_keeps_it() {
    let fx = fixture();
    let mailbox = MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    );
    let mut asleep = idle_commands();
    asleep.push(AgentCommand::Sleep);
    let mut stopped = idle_commands();
    stopped.push(AgentCommand::Stop);
    let asleep = save_agent(&fx.deps, fx.project, "asleep", "core", &asleep).await;
    let stopped = save_agent(&fx.deps, fx.project, "stopped", "core", &stopped).await;
    for (agent, wake) in [(asleep.id(), false), (stopped.id(), true)] {
        mailbox
            .post_system_note(fx.project, agent, "note".into(), "body".into(), wake)
            .await
            .unwrap();
        assert_eq!(fx.deps.messages.inbox(agent, true).await.unwrap().len(), 1);
    }
    assert_eq!(fx.deliverer.recorded().len(), 0);

    mailbox
        .post_system_note(fx.project, asleep.id(), "note".into(), "body".into(), true)
        .await
        .unwrap();

    assert_eq!(fx.deliverer.recorded().len(), 1);
}
