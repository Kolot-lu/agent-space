//! Git worktree lifecycle and folder scanning for agent sandboxes.

mod cmd;
mod folder_scan;
mod helpers;
mod merge;
mod review;
mod workspace;

pub use folder_scan::GitFolderScanner;
pub use workspace::GitWorkspace;
