//! Behaviour suite for [`MessageRepo`].

use crate::ports::{Clock, IdGen, MessageRepo};
use crate::testing::suites::helpers::unwrap_ok;
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::{AgentId, Message, MessageId, MessageKind, ProjectId, Recipient, Sender};
use std::time::Duration;
use time::OffsetDateTime;

fn sample_message(
    id: MessageId,
    project: ProjectId,
    to: Recipient,
    created_at: OffsetDateTime,
    body: &str,
) -> Option<Message> {
    unwrap_ok(Message::new(
        id,
        project,
        Sender::User,
        to,
        MessageKind::Note,
        "subject".into(),
        body.into(),
        None,
        created_at,
    ))
}

fn assert_ids(messages: &[Message], expected: &[MessageId]) {
    assert_eq!(messages.len(), expected.len());
    for (message, id) in messages.iter().zip(expected.iter()) {
        assert_eq!(message.id(), *id);
    }
}

/// Runs the generic [`MessageRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn MessageRepo) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);
    let project = ProjectId::from_uuid(ids.next_uuid());
    let agent = AgentId::from_uuid(ids.next_uuid());
    let other = AgentId::from_uuid(ids.next_uuid());
    let missing = MessageId::from_uuid(ids.next_uuid());

    assert!(matches!(repo.get(missing).await, Ok(None)));

    let id_other = MessageId::from_uuid(ids.next_uuid());
    let id_old = MessageId::from_uuid(ids.next_uuid());
    let id_mid = MessageId::from_uuid(ids.next_uuid());
    let id_new = MessageId::from_uuid(ids.next_uuid());

    let Some(for_other) = sample_message(
        id_other,
        project,
        Recipient::Agent { id: other },
        clock.now(),
        "other",
    ) else {
        return;
    };
    clock.advance(Duration::from_secs(1));
    let Some(mut oldest) = sample_message(
        id_old,
        project,
        Recipient::Agent { id: agent },
        clock.now(),
        "old",
    ) else {
        return;
    };
    clock.advance(Duration::from_secs(1));
    let Some(middle) = sample_message(
        id_mid,
        project,
        Recipient::Agent { id: agent },
        clock.now(),
        "mid",
    ) else {
        return;
    };
    clock.advance(Duration::from_secs(1));
    let Some(newest) = sample_message(
        id_new,
        project,
        Recipient::Agent { id: agent },
        clock.now(),
        "new",
    ) else {
        return;
    };

    assert!(repo.save(&newest).await.is_ok());
    assert!(repo.save(&oldest).await.is_ok());
    assert!(repo.save(&middle).await.is_ok());
    assert!(repo.save(&for_other).await.is_ok());

    oldest.mark_read(clock.now());
    assert!(repo.save(&oldest).await.is_ok());

    let inbox_all = repo.inbox(agent, false).await;
    assert!(inbox_all.is_ok());
    if let Ok(messages) = inbox_all {
        assert_ids(&messages, &[id_old, id_mid, id_new]);
    }

    let inbox_unread = repo.inbox(agent, true).await;
    assert!(inbox_unread.is_ok());
    if let Ok(messages) = inbox_unread {
        assert_ids(&messages, &[id_mid, id_new]);
    }

    let limited = repo.list_by_project(project, 2).await;
    assert!(limited.is_ok());
    if let Ok(messages) = limited {
        assert_ids(&messages, &[id_mid, id_new]);
    }

    let mut updated = middle.clone();
    updated.mark_read(clock.now());
    assert!(repo.save(&updated).await.is_ok());
    let round_trip = repo.get(id_mid).await;
    assert!(matches!(round_trip, Ok(Some(ref message)) if message.read_at().is_some()));

    let attach = kas_domain::AttachmentId::from_uuid(ids.next_uuid());
    let with_files = newest.clone().with_attachments(vec![attach]);
    assert!(repo.save(&with_files).await.is_ok());
    let loaded = repo.get(id_new).await;
    assert!(matches!(
        loaded,
        Ok(Some(ref message)) if message.attachments() == [attach]
    ));

    check_target_round_trip(repo, &ids, with_files, project).await;
}

/// A saved target comes back from `get` and `list_by_project`.
async fn check_target_round_trip(
    repo: &dyn MessageRepo,
    ids: &SequentialIdGen,
    message: Message,
    project: ProjectId,
) {
    let id = message.id();
    let target = kas_domain::MessageTarget::Changeset {
        id: kas_domain::ChangesetId::from_uuid(ids.next_uuid()),
    };
    assert!(repo.save(&message.with_target(Some(target))).await.is_ok());
    let targeted = repo.get(id).await;
    assert!(matches!(
        targeted,
        Ok(Some(ref message)) if message.target() == Some(target)
    ));
    let listed = repo.list_by_project(project, 10).await;
    assert!(matches!(
        listed,
        Ok(ref messages) if messages.iter().filter(|m| m.target() == Some(target)).count() == 1
    ));
}
