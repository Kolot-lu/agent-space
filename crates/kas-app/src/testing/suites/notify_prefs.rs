//! Behaviour suite for [`NotifyPrefsStore`].

use crate::services::{EnabledKinds, NoticeKind, NotifyPrefsStore};
use crate::testing::suites::helpers::unwrap_ok;

/// Runs the generic notify-prefs checks against `store`, which must start empty.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(store: &dyn NotifyPrefsStore) {
    assert_eq!(unwrap_ok(store.load().await), Some(None));

    let mut kinds = EnabledKinds::defaults();
    kinds.set(NoticeKind::TaskDone, true);
    kinds.set(NoticeKind::NeedsInput, false);
    assert!(unwrap_ok(store.save(&kinds).await).is_some());
    let loaded = unwrap_ok(store.load().await).flatten();
    assert_eq!(
        loaded.as_ref().map(|k| k.is_on(NoticeKind::TaskDone)),
        Some(true)
    );
    assert_eq!(
        loaded.as_ref().map(|k| k.is_on(NoticeKind::NeedsInput)),
        Some(false)
    );
    assert_eq!(
        loaded.as_ref().map(|k| k.is_on(NoticeKind::BudgetExceeded)),
        Some(true)
    );

    kinds.set(NoticeKind::NeedsInput, true);
    assert!(unwrap_ok(store.save(&kinds).await).is_some());
    assert_eq!(unwrap_ok(store.load().await).flatten(), Some(kinds));
}
