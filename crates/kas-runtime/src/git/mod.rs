//! Git worktree lifecycle, folder scanning and code-map file reads.

mod changed;
mod checkpoint;
mod clone;
pub(crate) mod cmd;
pub(crate) mod exclude;
mod folder_scan;
mod hand_in;
pub(crate) mod helpers;
mod landed;
mod merge;
mod merge_queue;
mod numstat;
mod push;
mod repo_files;
mod repo_status;
mod review;
mod setup;
mod setup_install;
mod unsaved;
mod workspace;

pub use clone::GitRepoCloner;
pub use folder_scan::GitFolderScanner;
pub use repo_files::GitRepoFiles;
pub use setup::SystemGitSetup;
pub use workspace::GitWorkspace;
