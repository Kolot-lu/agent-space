//! Overlap listing UI command.

use super::{Handler, failure};
use crate::mapping;
use kas_protocol::{CommandOutput, Outcome, ProjectId};

impl Handler {
    pub(super) async fn get_overlaps(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.overlap.overlaps(id).await {
                Ok(overlaps) => Outcome::Success {
                    output: CommandOutput::Overlaps {
                        overlaps: overlaps.iter().map(mapping::overlap).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }
}
