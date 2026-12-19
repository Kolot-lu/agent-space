//! Behaviour suite for [`AccountUsageRepo`].

use crate::ports::AccountUsageRepo;
use crate::testing::sample_account_usage;
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::ProviderId;
use time::OffsetDateTime;

/// Runs the generic account-usage checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(repo: &dyn AccountUsageRepo) {
    assert!(matches!(unwrap_ok(repo.list().await), Some(list) if list.is_empty()));

    let Some(claude) = unwrap_ok(ProviderId::new("claude")) else {
        return;
    };
    let Some(cursor) = unwrap_ok(ProviderId::new("cursor")) else {
        return;
    };
    let cursor_usage = sample_for(cursor.clone(), 10.0, None);
    let claude_usage = sample_for(claude.clone(), 120.5, Some(OffsetDateTime::UNIX_EPOCH));
    assert!(repo.save(&cursor_usage).await.is_ok());
    assert!(repo.save(&claude_usage).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.list().await),
        Some(vec![claude_usage.clone(), cursor_usage])
    );

    let replaced = sample_for(claude, 42.0, None);
    assert!(repo.save(&replaced).await.is_ok());
    let listed = unwrap_ok(repo.list().await).unwrap_or_default();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed.first(), Some(&replaced));
}

fn sample_for(
    provider: ProviderId,
    used_percent: f64,
    resets_at: Option<OffsetDateTime>,
) -> kas_domain::AccountUsage {
    let mut usage = sample_account_usage();
    usage.provider = provider;
    usage.pools[0].scope = Some("opus".to_owned());
    usage.pools[0].meters[0].used_percent = Some(used_percent);
    usage.pools[0].meters[0].resets_at = resets_at;
    usage
}
