//! Coordinator-only MCP tools.

macro_rules! coord_writer {
    ($handler:expr, $ctx:expr) => {
        match $handler.require_coord_writer(&$ctx).await {
            Ok(caller) => caller,
            Err(reply) => return *reply,
        }
    };
}

mod agents;
mod autonomy;
mod checkpoints;
mod feed;
mod helpers;
mod overlaps;
mod permissions;
mod project;
mod tasks;
