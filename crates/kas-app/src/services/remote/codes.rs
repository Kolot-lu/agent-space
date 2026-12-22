//! In-memory pairing codes and the daemon-wide failure window.

use kas_domain::{DevicePermission, PairingCode, ct_eq};
use std::collections::VecDeque;
use time::{Duration, OffsetDateTime};

const CODE_TTL: Duration = Duration::minutes(10);
const MAX_CODE_FAILURES: u32 = 5;
const MAX_FAILURES_PER_HOUR: usize = 20;
const MAX_OPEN_CODES: usize = 8;

struct OpenCode {
    code: PairingCode,
    permission: DevicePermission,
    name: Option<String>,
    expires_at: OffsetDateTime,
    failures: u32,
}

/// What a matched code grants.
pub(super) struct Redeemed {
    pub(super) permission: DevicePermission,
    pub(super) name: Option<String>,
}

/// Open codes plus failed-attempt bookkeeping. Callers wrap it in a mutex.
#[derive(Default)]
pub(super) struct Codes {
    open: Vec<OpenCode>,
    failed: VecDeque<OffsetDateTime>,
}

impl Codes {
    pub(super) fn create(
        &mut self,
        code: PairingCode,
        permission: DevicePermission,
        name: Option<String>,
        now: OffsetDateTime,
    ) -> OffsetDateTime {
        self.expire(now);
        if self.open.len() >= MAX_OPEN_CODES {
            self.open.remove(0);
        }
        let expires_at = now + CODE_TTL;
        self.open.push(OpenCode {
            code,
            permission,
            name,
            expires_at,
            failures: 0,
        });
        expires_at
    }

    /// Whether the hourly failure limit is reached.
    pub(super) fn limited(&mut self, now: OffsetDateTime) -> bool {
        self.expire(now);
        self.failed.len() >= MAX_FAILURES_PER_HOUR
    }

    /// Checks `input` against every open code without an early exit. A match consumes the code;
    /// a miss counts against every open code and the hourly window.
    pub(super) fn redeem(&mut self, input: &str, now: OffsetDateTime) -> Option<Redeemed> {
        self.expire(now);
        let parsed = PairingCode::parse(input).ok();
        let mut hit: Option<usize> = None;
        for (index, open) in self.open.iter().enumerate() {
            let probe = parsed.as_ref().map_or("", PairingCode::as_str);
            if ct_eq(open.code.as_str().as_bytes(), probe.as_bytes()) && hit.is_none() {
                hit = Some(index);
            }
        }
        if let Some(index) = hit {
            let open = self.open.remove(index);
            return Some(Redeemed {
                permission: open.permission,
                name: open.name,
            });
        }
        self.failed.push_back(now);
        for open in &mut self.open {
            open.failures += 1;
        }
        self.open.retain(|open| open.failures < MAX_CODE_FAILURES);
        None
    }

    /// Whether any unexpired, unused code is open.
    pub(super) fn any_open(&mut self, now: OffsetDateTime) -> bool {
        self.expire(now);
        !self.open.is_empty()
    }

    fn expire(&mut self, now: OffsetDateTime) {
        self.open.retain(|open| open.expires_at > now);
        let window_start = now - Duration::hours(1);
        while self.failed.front().is_some_and(|at| *at <= window_start) {
            self.failed.pop_front();
        }
    }
}
