//! Folder browsing and cloning on this device.

use super::{Handler, failure};
use kas_app::AppError;
use kas_protocol::{CommandOutput, DirEntryDto, Outcome};
use std::path::{Path, PathBuf};

impl Handler {
    /// Storage-zone folders of every project: extra roots beside the home folder.
    async fn zone_roots(&self) -> Vec<PathBuf> {
        match self.projects.list().await {
            Ok(projects) => projects.iter().map(kas_app::resolve_zone).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub(super) async fn browse_dirs(&self, path: Option<String>) -> Outcome {
        let zones = self.zone_roots().await;
        let folders = std::sync::Arc::clone(&self.folders);
        let listed = tokio::task::spawn_blocking(move || {
            folders.list(path.as_deref().map(Path::new), &zones)
        })
        .await;
        match listed {
            Ok(Ok(listing)) => Outcome::Success {
                output: CommandOutput::DirListing {
                    path: text(&listing.path),
                    parent: listing.parent.as_deref().map(text),
                    entries: listing
                        .entries
                        .iter()
                        .map(|item| DirEntryDto {
                            name: item.name.clone(),
                            path: text(&item.path),
                            is_git: item.is_git,
                        })
                        .collect(),
                },
            },
            Ok(Err(err)) => failure(err),
            Err(err) => failure(AppError::Runtime(format!("folder listing stopped: {err}"))),
        }
    }

    pub(super) async fn clone_repo(&self, url: String, into: String) -> Outcome {
        let zones = self.zone_roots().await;
        let target = match self.folders.resolve(Path::new(&into), &zones) {
            Ok(target) => target,
            Err(err) => return failure(err),
        };
        let cloner = match self.folders.cloner() {
            Ok(cloner) => cloner,
            Err(err) => return failure(err),
        };
        match cloner.clone_repo(&url, &target).await {
            Ok(()) => Outcome::Success {
                output: CommandOutput::ClonedRepo {
                    path: text(&target),
                },
            },
            Err(err) => failure(err),
        }
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
