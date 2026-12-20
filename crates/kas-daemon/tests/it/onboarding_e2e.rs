//! Daemon-level onboarding: fixture scan, coordinator MCP, user approval, no secret leaks.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

#[tokio::test]
async fn onboarding_runs_end_to_end_without_leaking_secret_values() {
    let mut boot = crate::common::boot().await;
    let sheet_id = crate::common::assert_scan(&mut boot.ui, &boot.project).await;
    crate::common::assert_note(&mut boot.ui, &boot.project, &sheet_id).await;
    let mcp = crate::common::play_coordinator(
        boot.relay.mcp_router.clone(),
        &boot.token,
        sheet_id.as_str(),
    )
    .await;
    crate::common::approve_secrets(&mut boot.ui, boot.project.clone(), sheet_id).await;
    for frame in &boot.ui.seen {
        assert!(crate::common::text_omits(frame, &crate::common::SECRETS));
    }
    for text in &mcp {
        assert!(crate::common::text_omits(text, &crate::common::SECRETS));
    }
    crate::common::sqlite_omits(boot.data.path(), &crate::common::SECRETS);
}
