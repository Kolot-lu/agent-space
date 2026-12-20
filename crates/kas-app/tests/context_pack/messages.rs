use super::support::{
    assign, built_pack, create_task, pack_fx, spec_with_files, unread_note, worker_id,
};
use kas_app::ProjectScope;
use kas_domain::PackSectionKind;
use time::OffsetDateTime;

#[tokio::test]
async fn unread_messages_of_assignee_are_included() {
    let fx = pack_fx().await;
    let worker = worker_id(&fx).await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    assign(&fx, task.id(), worker).await;
    unread_note(
        &fx,
        worker,
        "please read the pack notes",
        OffsetDateTime::UNIX_EPOCH,
    )
    .await;
    let pack = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    let messages = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Messages)
        .expect("messages");
    assert!(
        messages
            .items
            .iter()
            .any(|item| item.text.contains("please read the pack notes")),
        "{:?}",
        messages.items
    );
}

#[tokio::test]
async fn unassigned_task_has_no_messages_section_items() {
    let fx = pack_fx().await;
    unread_note(
        &fx,
        worker_id(&fx).await,
        "should stay out of an unassigned pack",
        OffsetDateTime::UNIX_EPOCH,
    )
    .await;
    let pack = built_pack(&fx, "pack briefing").await;
    let count = pack
        .sections
        .iter()
        .filter(|section| section.kind == PackSectionKind::Messages)
        .map(|section| section.items.len())
        .sum::<usize>();
    assert_eq!(count, 0);
}
