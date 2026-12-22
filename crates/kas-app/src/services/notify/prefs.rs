//! Event switches: which kinds notify on this daemon.

use super::notice::NoticeKind;
use crate::AppResult;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// The set of kinds that notify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnabledKinds(BTreeSet<NoticeKind>);

impl EnabledKinds {
    /// The design defaults.
    #[must_use]
    pub fn defaults() -> Self {
        Self(
            NoticeKind::ALL
                .into_iter()
                .filter(|kind| kind.default_on())
                .collect(),
        )
    }

    /// Whether `kind` notifies.
    #[must_use]
    pub fn is_on(&self, kind: NoticeKind) -> bool {
        self.0.contains(&kind)
    }

    /// Switches one kind.
    pub fn set(&mut self, kind: NoticeKind, on: bool) {
        if on {
            self.0.insert(kind);
        } else {
            self.0.remove(&kind);
        }
    }

    /// Every kind with its state, in [`NoticeKind::ALL`] order.
    #[must_use]
    pub fn entries(&self) -> Vec<(NoticeKind, bool)> {
        NoticeKind::ALL
            .into_iter()
            .map(|kind| (kind, self.is_on(kind)))
            .collect()
    }
}

/// Persistence of [`EnabledKinds`] (stored per daemon).
#[async_trait::async_trait]
pub trait NotifyPrefsStore: Send + Sync {
    /// Loads the stored switches; `None` when the user never changed one.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn load(&self) -> AppResult<Option<EnabledKinds>>;

    /// Stores the switches.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn save(&self, kinds: &EnabledKinds) -> AppResult<()>;
}

/// In-memory store for tests and fresh installs without a data dir.
#[derive(Default)]
pub struct MemoryNotifyPrefs {
    kinds: Mutex<Option<EnabledKinds>>,
}

#[async_trait::async_trait]
impl NotifyPrefsStore for MemoryNotifyPrefs {
    async fn load(&self) -> AppResult<Option<EnabledKinds>> {
        Ok(super::super::lock(&self.kinds).clone())
    }

    async fn save(&self, kinds: &EnabledKinds) -> AppResult<()> {
        *super::super::lock(&self.kinds) = Some(kinds.clone());
        Ok(())
    }
}
