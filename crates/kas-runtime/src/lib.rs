//! Process supervision, process-tree control, git worktrees and system observation.
//!
//! Supervises processes, kills process trees, manages git worktrees and observes system load.
//! All process spawning and git command execution goes through this crate. It does not own
//! provider protocol logic or SQL.

pub mod archive;
mod archive_unpacker;
mod attachment_copy;
mod attachment_files;
mod attachment_unpack;
pub mod commands;
mod env_guard;
mod error;
pub mod fetch;
pub mod git;
#[cfg(unix)]
mod login_path;
pub mod net;
pub mod process;
mod progress;
mod project_assets;
mod run_log;
mod run_log_io;
mod run_log_prune;
mod run_log_writer;
mod screenshot;
pub mod secrets;
pub mod service;
mod skills;
mod storage;
mod transfer_files;
mod transfer_path;
mod transfer_zip;
pub mod update;
mod url_opener;
mod user_presence;

#[cfg(feature = "testing")]
pub mod testing;

pub use archive_unpacker::FsArchiveUnpacker;
pub use attachment_files::FsAttachmentFiles;
pub use commands::{ProcessCommandRunner, SysinfoHostProbe, SysinfoMonitor};
pub use env_guard::FsEnvGuardFiles;
pub use error::RuntimeError;
pub use fetch::HttpArtifactFetcher;
pub use git::{GitFolderScanner, GitRepoCloner, GitRepoFiles, GitWorkspace, SystemGitSetup};
#[cfg(unix)]
pub use login_path::{LOGIN_PATH_TIMEOUT, LoginPath, account_name, login_path};
pub use net::{OsListeningPorts, SysinfoProcessInfo};
pub use process::{
    ChildHandle, DetachedSpec, KILL_TREE_GRACE, ProcessLine, ProcessRunner, ProcessTreeSpawner,
    SpawnOptions, SshForward, SshForwardSet, SshForwardSpec, StdioKind, control_path_template,
    kill_process, kill_tree, spawn_detached,
};
pub use progress::RunnerProgressParsers;
pub use project_assets::FsProjectAssets;
pub use run_log::FileRunLogStore;
pub use screenshot::ChromeScreenshotTaker;
pub use secrets::{
    FileVaultSecretStore, KeychainBundleStore, KeyringSecretStore, SecretStoreChain,
};
pub use skills::FsSkillFiles;
pub use storage::FsStorageScanner;
pub use transfer_files::FsTransferFiles;
pub use url_opener::SystemUrlOpener;
pub use user_presence::OsUserPresence;
