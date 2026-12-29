//! Process spawning and process-tree kill.

mod child;
mod detach;
mod kill;
mod process_child;
mod runner;
mod spawner;
mod ssh_forward;
mod ssh_forward_set;
mod stdin;

pub use child::ChildHandle;
pub use detach::{DetachedSpec, spawn_detached};
#[cfg(unix)]
pub(crate) use kill::signal_group;
pub use kill::{KILL_TREE_GRACE, kill_process, kill_tree};
pub(crate) use process_child::ProcessChild;
pub use runner::{ProcessLine, ProcessRunner, SpawnOptions, StdioKind};
pub use spawner::ProcessTreeSpawner;
pub use ssh_forward::{SshForward, SshForwardSpec};
pub use ssh_forward_set::{SshForwardSet, control_path_template};
