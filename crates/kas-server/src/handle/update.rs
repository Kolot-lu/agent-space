//! Daemon self-update commands.

use super::{Handler, failure, mapped};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, UpdateSettings};

impl Handler {
    pub(super) fn get_update_status(&self) -> Outcome {
        status_output(&self.update.status())
    }

    pub(super) async fn check_for_update(&self) -> Outcome {
        mapped(self.update.check().await, |status| {
            status_output_of(&status)
        })
    }

    pub(super) async fn apply_update(&self, version: String, force: bool) -> Outcome {
        mapped(self.update.apply(&version, force).await, |status| {
            status_output_of(&status)
        })
    }

    pub(super) async fn cancel_update(&self) -> Outcome {
        mapped(self.update.cancel().await, |status| {
            status_output_of(&status)
        })
    }

    pub(super) async fn set_update_settings(&self, settings: UpdateSettings) -> Outcome {
        let wanted = mapping::update_settings_in(settings);
        match self.update.set_settings(wanted).await {
            Ok(stored) => Outcome::Success {
                output: CommandOutput::UpdateSettings {
                    settings: mapping::update_settings(stored),
                },
            },
            Err(err) => failure(err),
        }
    }
}

fn status_output(status: &kas_app::UpdateStatus) -> Outcome {
    Outcome::Success {
        output: status_output_of(status),
    }
}

fn status_output_of(status: &kas_app::UpdateStatus) -> CommandOutput {
    CommandOutput::UpdateStatus {
        status: mapping::update_status(status),
    }
}
