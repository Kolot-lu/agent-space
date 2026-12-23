//! Session-reload, start-failure and process-id knobs for [`super::FakeConnector`].

use super::FakeConnector;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Which providers reload sessions, armed start failures and fake pids.
#[derive(Default)]
pub(super) struct ResumeKnobs {
    providers: Mutex<HashSet<ProviderId>>,
    fail_next: AtomicBool,
    fail_starts: Mutex<u32>,
    pids: AtomicBool,
    next_pid: AtomicU32,
}

impl ResumeKnobs {
    pub(super) fn set(&self, provider: ProviderId, supports: bool) {
        let mut set = lock(&self.providers);
        if supports {
            set.insert(provider);
        } else {
            set.remove(&provider);
        }
    }

    pub(super) fn supports(&self, provider: &ProviderId) -> bool {
        lock(&self.providers).contains(provider)
    }

    /// Fails armed starts, like a provider that cannot launch or whose `session/load` failed.
    pub(super) fn check(&self, resuming: bool) -> AppResult<()> {
        let armed = {
            let mut left = lock(&self.fail_starts);
            let armed = *left > 0;
            *left = left.saturating_sub(1);
            armed
        };
        if armed {
            return Err(AppError::Provider("start failed".into()));
        }
        if resuming && self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(AppError::Provider(
                "session/load failed: unknown session".into(),
            ));
        }
        Ok(())
    }

    /// A fresh fake pid when pids are on.
    pub(super) fn next_pid(&self) -> Option<u32> {
        self.pids
            .load(Ordering::SeqCst)
            .then(|| 10_000 + self.next_pid.fetch_add(1, Ordering::SeqCst))
    }
}

impl FakeConnector {
    /// Makes `supports_resume(provider)` answer `supports`; reloads then keep the session id.
    pub fn set_resume(&self, provider: ProviderId, supports: bool) {
        self.resume.set(provider, supports);
    }

    /// Makes the next start with `resume_session` fail with a provider error.
    pub fn fail_next_resume(&self) {
        self.resume.fail_next.store(true, Ordering::SeqCst);
    }

    /// Makes the next `count` starts fail with a provider error, reloads and fresh starts alike.
    pub fn fail_next_starts(&self, count: u32) {
        *lock(&self.resume.fail_starts) = count;
    }

    /// Gives every new session a fake pid, so it counts toward the live-session cap.
    pub fn assign_pids(&self) {
        self.resume.pids.store(true, Ordering::SeqCst);
    }
}
