//! Notification event switches.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, NoticeKindDto, Outcome};

impl Handler {
    pub(super) fn notify_settings(&self) -> Outcome {
        Outcome::Success {
            output: CommandOutput::NotifySettings {
                events: mapping::notify_events(&self.notify.event_switches()),
            },
        }
    }

    pub(super) async fn set_notify_event(&self, kind: NoticeKindDto, enabled: bool) -> Outcome {
        match self
            .notify
            .set_event_switch(mapping::notice_kind_from_wire(kind), enabled)
            .await
        {
            Ok(switches) => Outcome::Success {
                output: CommandOutput::NotifySettings {
                    events: mapping::notify_events(&switches),
                },
            },
            Err(err) => failure(err),
        }
    }
}
