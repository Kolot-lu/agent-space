//! Preview commands: screenshots and settings.

use super::{Handler, failure};
use crate::mapping;
use kas_app::{ProjectScope, ScreenshotRequest};
use kas_protocol::{AgentId, CommandOutput, Outcome};

/// The most screenshots one list call returns.
const MAX_LIST: u32 = 100;

impl Handler {
    pub(super) async fn capture_preview_screenshot(
        &self,
        agent: AgentId,
        request: ScreenshotRequest,
    ) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            match self.preview.capture(ProjectScope::Owner, id, request).await {
                Ok(attachment) => Outcome::Success {
                    output: CommandOutput::Attachment {
                        attachment: mapping::attachment(&attachment),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_preview_screenshots(&self, agent: AgentId, limit: u32) -> Outcome {
        self.with_agent_id(agent, |id| async move {
            let limit = usize::try_from(limit.min(MAX_LIST)).unwrap_or(0);
            match self
                .preview
                .list_screenshots(ProjectScope::Owner, id, limit)
                .await
            {
                Ok(shots) => Outcome::Success {
                    output: CommandOutput::Attachments {
                        attachments: shots.iter().map(mapping::attachment).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_preview_settings(&self) -> Outcome {
        match self.preview.browser_path().await {
            Ok(browser_path) => settings_ok(browser_path),
            Err(err) => failure(err),
        }
    }

    pub(super) async fn set_preview_settings(&self, browser_path: Option<String>) -> Outcome {
        match self.preview.set_browser_path(browser_path).await {
            Ok(stored) => settings_ok(stored),
            Err(err) => failure(err),
        }
    }
}

fn settings_ok(browser_path: Option<String>) -> Outcome {
    Outcome::Success {
        output: CommandOutput::PreviewSettings { browser_path },
    }
}
