//! Git setup UI commands: detect, install, save the commit identity.

use super::{Handler, failure};
use crate::mapping;
use kas_app::AppResult;
use kas_app::ports::GitSetup;
use kas_protocol::{CommandOutput, Outcome};

impl Handler {
    pub(super) async fn get_git_setup(&self) -> Outcome {
        match self.folders.git_setup() {
            Ok(port) => git_outcome(port.read().await),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn install_git(&self) -> Outcome {
        match self.folders.git_setup() {
            Ok(port) => git_outcome(port.install().await),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_git_identity(&self, name: String, email: String) -> Outcome {
        match self.folders.git_setup() {
            Ok(port) => git_outcome(port.set_identity(&name, &email).await),
            Err(err) => failure(err),
        }
    }
}

fn git_outcome(result: AppResult<GitSetup>) -> Outcome {
    match result {
        Ok(setup) => Outcome::Success {
            output: CommandOutput::GitSetup {
                setup: mapping::git_setup(&setup),
            },
        },
        Err(err) => failure(err),
    }
}
