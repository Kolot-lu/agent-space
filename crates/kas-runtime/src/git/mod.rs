//! Git worktree lifecycle and folder scanning for agent sandboxes.

mod checkpoint;
mod cmd;
mod folder_scan;
mod helpers;
mod merge;
mod numstat;
mod review;
mod workspace;

pub use folder_scan::GitFolderScanner;
pub use workspace::GitWorkspace;
