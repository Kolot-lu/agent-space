//! Account-usage list UI command.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn list_account_usage(&self) -> Outcome {
        match self.deps.account_usage.list().await {
            Ok(usage) => Outcome::Success {
                output: CommandOutput::AccountUsage {
                    usage: usage.iter().map(mapping::account_usage).collect(),
                },
            },
            Err(err) => failure(err),
        }
    }
}
