//! GitHub check-runs and commit statuses folded into one [`ForgeCi`].

use super::GitHubClient;
use crate::http::{Request, join_query};
use crate::text::{is_numeric_id, parse_json, tail};
use kas_app::AppResult;
use kas_app::ports::{ForgeAuth, ForgeCheck, ForgeCheckRef, ForgeCi};
use kas_domain::{CiState, ForgeSlug};
use serde::Deserialize;

#[derive(Deserialize)]
struct RunList {
    check_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    id: u64,
    name: String,
    status: String,
    conclusion: Option<String>,
    html_url: Option<String>,
    output: Option<Output>,
}

#[derive(Deserialize)]
struct Output {
    title: Option<String>,
    summary: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Combined {
    #[serde(default)]
    statuses: Vec<Status>,
}

#[derive(Deserialize)]
struct Status {
    context: String,
    state: String,
    target_url: Option<String>,
}

impl Run {
    fn failed(&self) -> bool {
        matches!(
            self.conclusion.as_deref(),
            Some("failure" | "timed_out" | "cancelled" | "action_required" | "startup_failure")
        )
    }
}

fn fold(runs: Vec<Run>, statuses: Vec<Status>) -> ForgeCi {
    let mut failed: Vec<String> = Vec::new();
    let mut pending = false;
    let mut checks = Vec::new();
    for run in &runs {
        if run.failed() {
            failed.push(run.name.clone());
        } else if run.status != "completed" {
            pending = true;
        }
    }
    for status in &statuses {
        match status.state.as_str() {
            "failure" | "error" => failed.push(status.context.clone()),
            "pending" => pending = true,
            _ => {}
        }
    }
    checks.extend(runs.into_iter().map(|run| ForgeCheck {
        name: run.name,
        url: run.html_url,
        log_ref: ForgeCheckRef {
            id: run.id.to_string(),
        },
    }));
    checks.extend(statuses.into_iter().map(|status| ForgeCheck {
        name: status.context,
        url: status.target_url,
        log_ref: ForgeCheckRef { id: String::new() },
    }));
    let state = if !failed.is_empty() {
        CiState::Failure { checks: failed }
    } else if pending {
        CiState::Pending
    } else if checks.is_empty() {
        CiState::None
    } else {
        CiState::Success
    };
    ForgeCi { state, checks }
}

impl GitHubClient {
    pub(super) async fn ci(
        &self,
        auth: &ForgeAuth,
        slug: &ForgeSlug,
        sha: &str,
    ) -> AppResult<ForgeCi> {
        let base = &auth.api_base;
        let runs_url = join_query(
            base,
            &format!("repos/{slug}/commits/{sha}/check-runs"),
            &[("per_page", "100")],
        )?;
        let runs: RunList = parse_json(&self.http.send(Request::get(auth, runs_url)).await?.body)?;
        let status_url = join_query(base, &format!("repos/{slug}/commits/{sha}/status"), &[])?;
        let combined: Combined =
            parse_json(&self.http.send(Request::get(auth, status_url)).await?.body)?;
        Ok(fold(runs.check_runs, combined.statuses))
    }

    /// Check-run output text. The Actions log endpoint redirects to another host, which is refused.
    pub(super) async fn log_tail(
        &self,
        auth: &ForgeAuth,
        slug: &ForgeSlug,
        check: &ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>> {
        if !is_numeric_id(&check.id) {
            return Ok(None);
        }
        let path = format!("repos/{slug}/check-runs/{}", check.id);
        let url = join_query(&auth.api_base, &path, &[])?;
        let Some(body) = self.http.get_optional(auth, url).await? else {
            return Ok(None);
        };
        let run: Run = parse_json(&body)?;
        let text = run.output.map_or_else(String::new, joined);
        Ok((!text.is_empty()).then(|| tail(&text, max_bytes)))
    }
}

fn joined(output: Output) -> String {
    [output.title, output.summary, output.text]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
