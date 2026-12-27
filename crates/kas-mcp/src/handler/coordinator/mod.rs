//! Coordinator-only MCP tools.

macro_rules! coord_writer {
    ($handler:expr, $ctx:expr) => {
        match $handler.require_coord_writer(&$ctx).await {
            Ok(caller) => caller,
            Err(reply) => return *reply,
        }
    };
}

mod access_note;
mod agents;
mod ask_user;
mod autonomy;
mod checkpoints;
mod feed;
mod forge;
mod helpers;
mod merge_queue;
mod merge_queue_text;
mod onboarding_text;
mod overlaps;
mod permissions;
mod plan_import;
mod preview;
mod project;
mod questions;
mod review_queued;
mod review_text;
mod reviewer;
mod reviewer_text;
mod settings;
mod settings_labels;
mod settings_text;
mod stats;
mod stats_text;
mod tasks;
mod templates;
mod tooling;
mod tooling_text;
mod usage;
mod usage_text;

pub(in crate::handler) use settings_text::format_my_settings;
