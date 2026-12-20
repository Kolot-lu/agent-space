use super::same_missing::assert_same_missing;
use super::*;
use kas_app::ProjectScope;

#[tokio::test]
async fn send_to_foreign_agent_matches_missing() {
    let fx = fixture();
    let own = save_agent(&fx.deps, fx.project, "own", "core", &idle_commands()).await;
    let other = ProjectId::from_uuid(Uuid::from_u128(901));
    let foreign = save_agent(&fx.deps, other, "foreign", "core", &idle_commands()).await;
    let service = mailbox(&fx);
    let missing = AgentId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project);

    let err_f = service
        .send(
            scope,
            fx.project,
            Sender::User,
            Recipient::Agent { id: foreign.id() },
            MessageKind::Note,
            "hi".into(),
            "body".into(),
            None,
        )
        .await
        .unwrap_err();
    let err_m = service
        .send(
            scope,
            fx.project,
            Sender::User,
            Recipient::Agent { id: missing },
            MessageKind::Note,
            "hi".into(),
            "body".into(),
            None,
        )
        .await
        .unwrap_err();
    assert_same_missing(
        &err_f,
        &err_m,
        &foreign.id().to_string(),
        &missing.to_string(),
    );
    assert_eq!(
        service.inbox(foreign.id(), false).await.unwrap(),
        Vec::<kas_domain::Message>::new()
    );
    assert_eq!(
        service.inbox(own.id(), false).await.unwrap(),
        Vec::<kas_domain::Message>::new()
    );
}
