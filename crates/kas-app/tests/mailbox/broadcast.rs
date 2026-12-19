use super::*;

#[tokio::test]
async fn broadcast_fans_out() {
    let fx = fixture();
    let a = save_agent(&fx.deps, fx.project, "alpha", "core", &idle_commands()).await;
    let b = save_agent(&fx.deps, fx.project, "beta", "ui", &idle_commands()).await;
    let service = mailbox(&fx);
    let messages = service
        .send(
            fx.project,
            Sender::System,
            Recipient::Broadcast,
            MessageKind::Note,
            "all".into(),
            "everyone".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(messages.len(), 2);
    let saved = fx
        .bus
        .published()
        .into_iter()
        .filter(|event| matches!(event, AppEvent::MessageSaved { .. }))
        .count();
    // One save per fan-out row, plus one mark_read save per successful auto-delivery.
    assert_eq!(saved, 4);
    let ids: Vec<AgentId> = messages
        .iter()
        .filter_map(|message| match message.to() {
            Recipient::Agent { id } => Some(*id),
            _ => None,
        })
        .collect();
    assert!(ids.contains(&a.id()));
    assert!(ids.contains(&b.id()));
    assert_eq!(fx.deliverer.recorded().len(), 2);
}

#[tokio::test]
async fn broadcast_skips_sender_and_rejects_empty() {
    let fx = fixture();
    let sender = save_agent(&fx.deps, fx.project, "coord", "lead", &idle_commands()).await;
    let peer = save_agent(&fx.deps, fx.project, "worker", "core", &idle_commands()).await;
    let service = mailbox(&fx);
    let messages = service
        .send(
            fx.project,
            Sender::Agent { id: sender.id() },
            Recipient::Broadcast,
            MessageKind::Note,
            "plan".into(),
            "first plan".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].to(), &Recipient::Agent { id: peer.id() });
    assert_eq!(service.inbox(sender.id(), false).await.unwrap().len(), 0);
    assert_eq!(service.inbox(peer.id(), false).await.unwrap().len(), 1);

    let alone = fixture();
    let only = save_agent(&alone.deps, alone.project, "solo", "lead", &idle_commands()).await;
    let alone_service = mailbox(&alone);
    let err = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Broadcast,
            MessageKind::Note,
            "echo".into(),
            "to myself".into(),
            None,
        )
        .await
        .expect_err("broadcast to self only must fail");
    assert!(
        matches!(
            err,
            kas_app::AppError::Validation(ref msg)
                if msg.contains("no other agent in this project receives broadcasts yet")
        ),
        "{err:?}"
    );
    assert_eq!(
        alone_service.inbox(only.id(), false).await.unwrap().len(),
        0
    );
    let role_err = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Role {
                name: RoleName::new("lead").unwrap(),
            },
            MessageKind::Note,
            "echo".into(),
            "to my own role".into(),
            None,
        )
        .await
        .expect_err("role fan-out to self only must fail");
    assert!(
        matches!(
            role_err,
            kas_app::AppError::Validation(ref msg) if msg.contains("has the role `lead`")
        ),
        "{role_err:?}"
    );

    let self_dm = alone_service
        .send(
            alone.project,
            Sender::Agent { id: only.id() },
            Recipient::Agent { id: only.id() },
            MessageKind::Note,
            "self".into(),
            "allowed".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(self_dm.len(), 1);
}
