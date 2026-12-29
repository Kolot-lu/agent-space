//! Provider setup snapshots on the wire. Secrets are never included.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Card state for a provider setup snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProviderSetupState {
    /// No binary was found on this computer.
    NotInstalled,
    /// Installs were found and the user has not chosen one yet.
    Found,
    /// An app-managed install is in progress.
    Installing,
    /// The provider's login CLI is running and a browser sign-in may be open.
    SigningIn,
    /// A binary is selected, but there is no login and no API key.
    NeedsSignIn,
    /// A binary is selected and a login or an API key is available.
    Ready,
    /// The selected binary could not be probed, or the last install failed.
    Problem,
}

/// In-flight browser sign-in. Present only while [`ProviderSetupState::SigningIn`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SignInProgress {
    /// Login URL extracted from the CLI, when known. Never includes codes or tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub login_url: Option<String>,
}

/// Stage of an app-managed install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InstallStep {
    /// Bytes are being downloaded.
    Download,
    /// Digests / signatures are being checked.
    Verify,
    /// The archive or executable is being placed on disk.
    Unpack,
}

/// Progress of an in-flight install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InstallProgress {
    /// Current stage.
    pub step: InstallStep,
    /// Bytes completed for the current download (or zero for non-download steps).
    pub done_bytes: u64,
    /// Total bytes when the server reported a size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub total_bytes: Option<u64>,
}

/// Where a provider binary came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BinarySource {
    /// Copy owned by this app.
    AppManaged,
    /// User install on PATH or under the home directory.
    UserInstall,
    /// Binary shipped inside the provider desktop app.
    DesktopBundle,
}

/// How the provider will authenticate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    /// The provider CLI already has a subscription login.
    Subscription,
    /// An API key stored by this app will be injected at launch.
    ApiKey,
}

/// A binary path and where it was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderBinary {
    /// Filesystem path.
    pub path: String,
    /// Install source.
    pub source: BinarySource,
}

/// Account label. Never includes tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountLabel {
    /// Account email, when the CLI reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    /// Plan or subscription tier, when the CLI reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<String>,
}

/// What the user can do about a [`SetupProblem`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SetupFix {
    /// The program runs but the account must sign in again.
    SignIn,
    /// The program is missing or does not start, and KAS manages it: install it again.
    Reinstall,
    /// The program is missing or does not start, and the user installed it: install a KAS copy
    /// beside it.
    InstallCopy,
    /// The program is missing or does not start, and another copy was found: use that one.
    UseFound,
    /// The last install or update did not finish; try it again.
    InstallFailed,
    /// Nothing the app can do directly; the message explains.
    #[default]
    Other,
}

/// A probe failure and an optional command to copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetupProblem {
    /// Human-readable failure. Must not contain secrets.
    pub message: String,
    /// What the user can do about it.
    #[serde(default)]
    pub fix: SetupFix,
    /// Optional shell command that may fix the problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fix_command: Option<String>,
}

/// The adapter download a provider still needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdapterDownload {
    /// Size of the download, when the release could be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub bytes: Option<u64>,
}

/// Setup snapshot for one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderSetupStatus {
    /// Provider id.
    pub provider: String,
    /// Card state.
    pub state: ProviderSetupState,
    /// Reported version, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Binary that will be launched, once one is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub binary: Option<ProviderBinary>,
    /// Install candidates. Present when `state` is `found`.
    pub found: Vec<ProviderBinary>,
    /// Authentication that will be used, when one is available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auth: Option<AuthMethod>,
    /// Account label from a subscription login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<AccountLabel>,
    /// Probe failure, when `state` is `problem`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub problem: Option<SetupProblem>,
    /// Install progress. Present only while `state` is `installing`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub install: Option<InstallProgress>,
    /// Sign-in progress. Present only while `state` is `signing_in`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sign_in: Option<SignInProgress>,
    /// True while the daemon cannot tell yet whether an API key is stored (the secrets vault
    /// is still opening); `state` may change once it opens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>")]
    #[ts(optional)]
    pub checking: bool,
    /// The CLI is here but KAS still has to download its adapter. With a chosen CLI the
    /// state is `problem`, so a client that does not read this field never shows ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub adapter_download: Option<AdapterDownload>,
}
