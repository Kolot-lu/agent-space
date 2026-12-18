//! Backup list / create / restore / keep-daily UI commands.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn list_backups(&self) -> Outcome {
        match self.data.list().await {
            Ok(list) => Outcome::Success {
                output: CommandOutput::BackupList {
                    list: mapping::backup_list(&list),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn create_backup(&self) -> Outcome {
        match self.data.create().await {
            Ok(backup) => Outcome::Success {
                output: CommandOutput::BackupInfo {
                    backup: mapping::backup_info(&backup),
                },
            },
            Err(err) => failure(err),
        }
    }

    pub(super) async fn restore_backup(&self, name: String) -> Outcome {
        match self.data.restore(name).await {
            Ok(outcome) => {
                // Reply first; graceful shutdown runs after the response is sent.
                self.shutdown.request();
                Outcome::Success {
                    output: CommandOutput::RestoreOutcome {
                        outcome: mapping::restore_outcome(&outcome),
                    },
                }
            }
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_backup_keep_daily(&self, keep: u32) -> Outcome {
        match self.data.set_keep_daily(keep).await {
            Ok(keep) => Outcome::Success {
                output: CommandOutput::BackupKeepDaily { keep },
            },
            Err(err) => failure(err),
        }
    }
}
