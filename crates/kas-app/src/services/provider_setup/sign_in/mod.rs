//! Browser sign-in / sign-out orchestration.

mod poll;
mod ports;

use super::ProviderSetupService;
use super::classify::route_problem;
use super::install::{BusyKind, BusyReservation, cancel_busy, map_busy_slot, with_busy_slot};
use super::status_overlay::signing_in_status;
use crate::ports::{CancelFlag, ProviderSetupState, ProviderSetupStatus, SetupFix, SetupProblem};
use crate::services::lock;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use poll::SignInPollTask;

pub use ports::ProviderAuthPorts;
pub(super) use ports::SignInTiming;

impl ProviderSetupService {
    /// Starts a browser sign-in for `provider`.
    ///
    /// # Errors
    /// Returns validation when no binary is chosen or the provider is busy, provider errors from
    /// the login CLI, or runtime errors from the URL opener.
    pub async fn sign_in(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        let previous = self.assemble(provider, None).await?;
        let Some((binary, _)) = previous.binary.clone() else {
            return Err(AppError::Validation(format!(
                "provider `{provider}` has no chosen binary; pick one before signing in"
            )));
        };
        let (reservation, cancel) = BusyReservation::try_begin(
            &self.installs,
            provider,
            BusyKind::SignIn,
            previous.clone(),
        )?;
        let started = match self
            .auth
            .start_sign_in(provider, &binary, cancel.clone())
            .await
        {
            Ok(started) => started,
            Err(err) => {
                drop(reservation);
                return Ok(self.fail_sign_in(provider, previous, &err));
            }
        };
        if let Some(url) = started.login_url.as_deref() {
            if !self.auth.allows_sign_in_url(provider, url) {
                cancel.cancel();
                drop(reservation);
                return Ok(self.fail_sign_in(
                    provider,
                    previous,
                    &AppError::Provider("unexpected sign-in address".into()),
                ));
            }
            if let Err(err) = self.opener.open(url) {
                cancel.cancel();
                drop(reservation);
                return Ok(self.fail_sign_in(provider, previous, &err));
            }
        }
        self.update_busy_slot(provider, |slot| {
            slot.login_url.clone_from(&started.login_url);
            slot.previous = previous.clone();
        });
        let signing = signing_in_status(provider, &previous, started.login_url.clone());
        self.clear_last_problem(provider);
        self.publish(signing.clone());
        reservation.disarm();
        self.spawn_sign_in_poll(provider.clone(), cancel, previous);
        Ok(signing)
    }

    /// Re-opens the stored login URL for an in-flight sign-in.
    ///
    /// # Errors
    /// Returns validation when nothing is signing in or no URL is stored.
    pub async fn reopen_sign_in(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        tokio::task::yield_now().await;
        let (url, previous) =
            with_busy_slot(self.installs.as_ref(), provider, BusyKind::SignIn, |slot| {
                let Some(url) = slot.login_url.clone() else {
                    return Err(AppError::Validation(format!(
                        "provider `{provider}` has no sign-in URL to reopen"
                    )));
                };
                Ok((url, slot.previous.clone()))
            })?;
        if !self.auth.allows_sign_in_url(provider, &url) {
            return Ok(self.fail_sign_in(
                provider,
                previous,
                &AppError::Provider("unexpected sign-in address".into()),
            ));
        }
        self.opener.open(&url)?;
        Ok(signing_in_status(provider, &previous, Some(url)))
    }

    /// Cancels an in-flight sign-in and restores the previous snapshot.
    ///
    /// # Errors
    /// Returns validation when nothing is signing in.
    pub async fn cancel_sign_in(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        tokio::task::yield_now().await;
        cancel_busy(self.installs.as_ref(), provider, BusyKind::SignIn)
    }

    /// Forgets the API key KAS holds for `provider` ("Sign out"). Never calls the CLI.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::clear_api_key`].
    pub async fn sign_out(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        self.clear_api_key(provider).await
    }

    /// Runs the CLI logout then re-reads status ("Sign out everywhere").
    ///
    /// # Errors
    /// Returns validation when no binary is chosen, or provider/runtime failures from logout.
    pub async fn sign_out_everywhere(
        &self,
        provider: &ProviderId,
    ) -> AppResult<ProviderSetupStatus> {
        self.ensure_available(provider)?;
        let status = self.assemble(provider, None).await?;
        let Some((binary, _)) = status.binary.clone() else {
            return Err(AppError::Validation(format!(
                "provider `{provider}` has no chosen binary"
            )));
        };
        self.auth.sign_out_everywhere(provider, &binary).await?;
        self.clear_last_problem(provider);
        let status = self.assemble(provider, None).await?;
        self.publish(status.clone());
        Ok(status)
    }

    pub(super) fn signing_in_overlay(&self, provider: &ProviderId) -> Option<ProviderSetupStatus> {
        map_busy_slot(self.installs.as_ref(), provider, BusyKind::SignIn, |slot| {
            signing_in_status(provider, &slot.previous, slot.login_url.clone())
        })
    }

    fn spawn_sign_in_poll(
        &self,
        provider: ProviderId,
        cancel: CancelFlag,
        previous: ProviderSetupStatus,
    ) {
        let task = SignInPollTask {
            ports: self.busy_job_ports(provider, cancel),
            previous,
            poll: self.sign_in_poll,
            timeout: self.sign_in_timeout,
        };
        tokio::spawn(async move {
            task.run().await;
        });
    }

    fn fail_sign_in(
        &self,
        provider: &ProviderId,
        mut previous: ProviderSetupStatus,
        err: &AppError,
    ) -> ProviderSetupStatus {
        let problem = if program_could_not_start(err) {
            let name = self.display_name(provider);
            match previous.binary.as_ref() {
                Some((path, _)) => SetupProblem::program_broken(&name, path),
                None => SetupProblem::new(
                    format!("The {name} program does not start."),
                    SetupFix::Reinstall,
                ),
            }
        } else {
            SetupProblem {
                fix_command: fix_command_for(provider, err),
                ..SetupProblem::new(err.to_string(), SetupFix::SignIn)
            }
        };
        previous.state = ProviderSetupState::Problem;
        previous.problem = Some(problem);
        route_problem(&mut previous);
        previous.install = None;
        previous.sign_in = None;
        if let Some(problem) = previous.problem.clone() {
            lock(&self.last_problems).insert(provider.as_str().to_owned(), problem);
        }
        self.publish(previous.clone());
        previous
    }
}

/// The login program was not there to start: the file is gone, so signing in again cannot help.
fn program_could_not_start(err: &AppError) -> bool {
    let message = err.to_string();
    message.contains("spawn") && is_not_found(&message)
}

fn is_not_found(message: &str) -> bool {
    message.contains("No such file or directory")
        || message.contains("os error 2")
        || message.contains("cannot find the file")
}

fn fix_command_for(provider: &ProviderId, err: &AppError) -> Option<String> {
    let message = err.to_string();
    if message.contains("auth login") || message.contains("terminal") {
        return match provider.as_str() {
            "claude" => Some("claude auth login".into()),
            "cursor" => Some("cursor-agent login".into()),
            _ => None,
        };
    }
    None
}
