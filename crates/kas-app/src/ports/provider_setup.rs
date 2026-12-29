//! Provider install/auth snapshot and the OS secret store.

use crate::AppResult;
use kas_domain::{ProviderId, SecretKey, SecretValue};
use std::path::{Path, PathBuf};

/// Card state for a provider setup snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderSetupState {
    /// No binary was found on this computer.
    NotInstalled,
    /// One or more installs were found and the user has not chosen one yet.
    Found,
    /// An app-managed install (download / verify / unpack) is in progress.
    Installing,
    /// The provider's login CLI is running and a browser sign-in may be open.
    SigningIn,
    /// A binary is selected, but there is no subscription login and no API key.
    NeedsSignIn,
    /// A binary is selected and a subscription login or an API key is available.
    Ready,
    /// The selected binary could not be probed, or the last install failed.
    Problem,
}

/// In-flight browser sign-in. Present only while [`ProviderSetupState::SigningIn`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInProgress {
    /// Login URL extracted from the CLI, when known. Never includes codes or tokens.
    pub login_url: Option<String>,
}

/// Stage of an app-managed install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    /// Bytes are being downloaded.
    Download,
    /// Digests / signatures are being checked.
    Verify,
    /// The archive or executable is being placed on disk.
    Unpack,
}

/// Progress of an in-flight install. Present only while [`ProviderSetupState::Installing`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallProgress {
    /// Current stage.
    pub step: InstallStep,
    /// Bytes completed for the current download (or zero for non-download steps).
    pub done_bytes: u64,
    /// Total bytes when the server reported a size.
    pub total_bytes: Option<u64>,
}

/// Where a provider binary came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinarySource {
    /// Copy owned by this app (download/install flow).
    AppManaged,
    /// User install: PATH, `~/.local/bin`, Homebrew, npm.
    UserInstall,
    /// Binary shipped inside the provider's desktop app bundle.
    DesktopBundle,
}

/// How the provider will authenticate once it is launched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMethod {
    /// The provider CLI already has a subscription login.
    Subscription,
    /// An API key stored by this app will be injected into the process environment.
    ApiKey,
}

/// Account label shown on a signed-in provider. Never includes tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountLabel {
    /// Account email, when the CLI reports one.
    pub email: Option<String>,
    /// Plan or subscription tier, when the CLI reports one.
    pub plan: Option<String>,
}

/// What the user can do about a [`SetupProblem`]. Decided by the daemon so the app never has to
/// guess it from the message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SetupFix {
    /// The program runs but the account must sign in again.
    SignIn,
    /// The program is missing or does not start, and KAS manages it: install it again.
    Reinstall,
    /// The program is missing or does not start, and the user installed it: install a KAS copy
    /// beside it. Their own folder is not touched.
    InstallCopy,
    /// The program is missing or does not start, and another copy was found: use that one.
    UseFound,
    /// The last install or update did not finish; try it again.
    InstallFailed,
    /// Nothing the app can do directly; the message explains.
    #[default]
    Other,
}

/// A probe failure the UI can show, plus an optional command to copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupProblem {
    /// Human-readable failure. Must not contain secrets.
    pub message: String,
    /// What the user can do about it.
    pub fix: SetupFix,
    /// Optional shell command that may fix the problem.
    pub fix_command: Option<String>,
}

impl SetupFix {
    /// Whether the program itself has to be replaced, whatever the way to do it.
    #[must_use]
    pub fn replaces_program(self) -> bool {
        matches!(self, Self::Reinstall | Self::InstallCopy | Self::UseFound)
    }
}

impl SetupProblem {
    /// A problem with no command to copy.
    #[must_use]
    pub fn new(message: impl Into<String>, fix: SetupFix) -> Self {
        Self {
            message: message.into(),
            fix,
            fix_command: None,
        }
    }

    /// The chosen program is not where it was saved. Setup routes the fix by who owns the file.
    #[must_use]
    pub fn program_missing(display_name: &str, path: &Path) -> Self {
        Self::new(
            format!("The {display_name} program is missing: {}", path.display()),
            SetupFix::Reinstall,
        )
    }

    /// The program is there but does not start. Setup routes the fix by who owns the file.
    #[must_use]
    pub fn program_broken(display_name: &str, path: &Path) -> Self {
        Self::new(
            format!(
                "The {display_name} program does not start: {}",
                path.display()
            ),
            SetupFix::Reinstall,
        )
    }
}

/// Setup snapshot for one provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSetupStatus {
    /// Provider this snapshot describes.
    pub provider: ProviderId,
    /// Card state.
    pub state: ProviderSetupState,
    /// Reported version of the binary that will be launched, when known.
    pub version: Option<String>,
    /// Binary that will be launched, once the user has chosen one or a probe selected it.
    pub binary: Option<(PathBuf, BinarySource)>,
    /// Install candidates. Populated when [`Self::state`] is [`ProviderSetupState::Found`].
    pub found: Vec<(PathBuf, BinarySource)>,
    /// Authentication that will be used, when one is available.
    pub auth: Option<AuthMethod>,
    /// Account label from a subscription login.
    pub account: Option<AccountLabel>,
    /// Probe failure, when [`Self::state`] is [`ProviderSetupState::Problem`].
    pub problem: Option<SetupProblem>,
    /// Install progress. [`Some`] only while [`Self::state`] is [`ProviderSetupState::Installing`].
    pub install: Option<InstallProgress>,
    /// Sign-in progress. [`Some`] only while [`Self::state`] is [`ProviderSetupState::SigningIn`].
    pub sign_in: Option<SignInProgress>,
    /// Whether an API key is stored is not known yet (the vault is still opening), so the
    /// state may change once it opens.
    pub checking: bool,
    /// The CLI is here but KAS still has to download its adapter. Sessions cannot start
    /// until then, so the state is never [`ProviderSetupState::Ready`] with a chosen CLI.
    pub adapter_download: Option<AdapterDownload>,
}

/// The adapter download a provider still needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterDownload {
    /// Size of the download, when the release could be read.
    pub bytes: Option<u64>,
}

impl ProviderSetupStatus {
    /// Snapshot in `state` with nothing detected, probed or in progress yet.
    #[must_use]
    pub fn empty(provider: ProviderId, state: ProviderSetupState) -> Self {
        Self {
            provider,
            state,
            version: None,
            binary: None,
            found: Vec::new(),
            auth: None,
            account: None,
            problem: None,
            install: None,
            sign_in: None,
            checking: false,
            adapter_download: None,
        }
    }
}

/// Detects provider installs and probes a chosen binary.
///
/// API keys and the persisted choice are applied by `ProviderSetupService`.
#[async_trait::async_trait]
pub trait ProviderSetup: Send + Sync {
    /// Detects installs and probes the binary persisted for `provider`, if any.
    ///
    /// # Errors
    /// Returns storage or probe failures.
    async fn status(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus>;

    /// Probes `path` as the binary to use for `provider`.
    ///
    /// Does not persist the choice.
    ///
    /// # Errors
    /// Returns probe failures.
    async fn use_binary(
        &self,
        provider: &ProviderId,
        path: PathBuf,
    ) -> AppResult<ProviderSetupStatus>;

    /// Whether `provider` runs through an adapter that is not on this computer yet.
    fn lacks_adapter(&self, _provider: &ProviderId) -> bool {
        false
    }
}

/// OS keychain (or an in-memory fake in tests).
///
/// Values never reach logs, the database or the UI.
pub trait SecretStore: Send + Sync {
    /// Reads a secret. `Ok(None)` when the entry does not exist.
    ///
    /// # Errors
    /// Returns keychain or storage failures.
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>>;

    /// Reads a secret only from what the store has already loaded, never from legacy
    /// per-key keychain items (so bulk readers such as redaction cause no keychain prompts).
    /// Defaults to [`Self::get`].
    ///
    /// # Errors
    /// Returns keychain or storage failures.
    fn get_loaded(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.get(key)
    }

    /// Writes a secret, replacing any previous value.
    ///
    /// # Errors
    /// Returns keychain or storage failures.
    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()>;

    /// Deletes a secret. Missing entries succeed.
    ///
    /// # Errors
    /// Returns keychain or storage failures.
    fn delete(&self, key: &SecretKey) -> AppResult<()>;

    /// Opens the store and blocks until it can answer; the OS may ask the user for a
    /// password first. Call it off the async workers. Stores that are always open succeed.
    ///
    /// # Errors
    /// Returns keychain or storage failures.
    fn unlock(&self) -> AppResult<()> {
        Ok(())
    }

    /// Whether reads answer without waiting for [`Self::unlock`]. Never blocks.
    fn is_open(&self) -> bool {
        true
    }

    /// Whether a value is stored under `key`, answered from what the store already holds.
    /// Never waits and never reads the OS keychain; `None` while that is not known yet.
    fn contains(&self, key: &SecretKey) -> Option<bool> {
        self.get_loaded(key).ok().map(|value| value.is_some())
    }
}
