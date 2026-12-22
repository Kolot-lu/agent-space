//! Deduplication and the per-agent burst limit for needs-input notices.

use super::notice::NoticeKind;
use crate::services::lock;
use kas_domain::AgentId;
use std::collections::HashMap;
use std::sync::Mutex;
use time::{Duration, OffsetDateTime};

const REMEMBER_FOR: Duration = Duration::minutes(10);
const BURST_GAP: Duration = Duration::seconds(30);

/// What to do with a candidate notice.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Admit {
    /// Drop it: the same item was already announced, or it is inside a burst.
    Skip,
    /// Send it; `folded` earlier notices of the same burst were held back.
    Send { folded: u32 },
}

#[derive(Default)]
struct State {
    seen: HashMap<(NoticeKind, String), OffsetDateTime>,
    bursts: HashMap<AgentId, Burst>,
}

struct Burst {
    last_sent: OffsetDateTime,
    folded: u32,
}

#[derive(Default)]
pub(super) struct Throttle {
    state: Mutex<State>,
}

impl Throttle {
    pub(super) fn admit(
        &self,
        now: OffsetDateTime,
        kind: NoticeKind,
        item: &str,
        agent: Option<AgentId>,
    ) -> Admit {
        let mut state = lock(&self.state);
        state.seen.retain(|_, at| now - *at < REMEMBER_FOR);
        if state.seen.contains_key(&(kind, item.to_owned())) {
            return Admit::Skip;
        }
        state.seen.insert((kind, item.to_owned()), now);
        let Some(agent) = agent.filter(|_| kind == NoticeKind::NeedsInput) else {
            return Admit::Send { folded: 0 };
        };
        match state.bursts.get_mut(&agent) {
            Some(burst) if now - burst.last_sent < BURST_GAP => {
                burst.folded += 1;
                Admit::Skip
            }
            Some(burst) => {
                let folded = std::mem::take(&mut burst.folded);
                burst.last_sent = now;
                Admit::Send { folded }
            }
            None => {
                state.bursts.insert(
                    agent,
                    Burst {
                        last_sent: now,
                        folded: 0,
                    },
                );
                Admit::Send { folded: 0 }
            }
        }
    }
}
