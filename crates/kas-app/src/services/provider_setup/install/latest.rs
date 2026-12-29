//! Telling whether the app-managed copy already is the latest release.

use crate::ports::{InstallPlan, Unpack};
use crate::services::provider_setup::ProviderSetupService;
use kas_domain::ProviderId;

/// File in a version folder that lists the downloads it was made from, one URL per line.
pub(super) const DOWNLOADS_NOTE: &str = ".downloads";

/// Text of [`DOWNLOADS_NOTE`] for `plan`.
pub(super) fn downloads_note(plan: &InstallPlan) -> String {
    plan.artifacts
        .iter()
        .map(|artifact| artifact.url.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

impl ProviderSetupService {
    /// Whether the copy this app made is the one of `plan` and is in use, so that updating
    /// would download what is already here.
    ///
    /// The note lists every download; an earlier copy has none and counts only when its
    /// version names its single download. A release with several parts (Claude Code and its
    /// adapter) is then fetched once more, which writes the note.
    pub(super) async fn has_latest(&self, provider: &ProviderId, plan: &InstallPlan) -> bool {
        let version_dir = self.provider_dir(provider).join(&plan.version);
        let entry = version_dir.join(&plan.entry);
        let chosen = self.settings.provider_binary(provider).await;
        if !matches!(chosen, Ok(Some(ref path)) if *path == entry) {
            return false;
        }
        let in_place = plan.artifacts.iter().all(|artifact| match artifact.unpack {
            Unpack::Executable | Unpack::TarGzFile | Unpack::ZipFile => {
                version_dir.join(&artifact.dest).is_file()
            }
            Unpack::TarGz | Unpack::Zip => true,
        });
        if !in_place || !entry.is_file() {
            return false;
        }
        match tokio::fs::read_to_string(version_dir.join(DOWNLOADS_NOTE)).await {
            Ok(note) => note == downloads_note(plan),
            Err(_) => plan.artifacts.len() == 1,
        }
    }
}
