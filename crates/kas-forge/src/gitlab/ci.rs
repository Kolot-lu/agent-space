//! GitLab pipelines and jobs folded into one [`ports::ForgeCi`].

use super::GitLabClient;
use super::types::{Job, Pipeline};
use crate::http::join_query;
use crate::text::{is_numeric_id, tail};
use kas_app::AppResult;
use kas_app::ports;
use kas_domain::CiState;

fn state_of(pipeline: &Pipeline, jobs: &[Job]) -> CiState {
    match pipeline.status.as_str() {
        "success" => CiState::Success,
        "skipped" => CiState::None,
        "failed" | "canceled" => {
            let mut names: Vec<String> = jobs
                .iter()
                .filter(|job| job.status == "failed" && !job.allow_failure)
                .map(|job| job.name.clone())
                .collect();
            if names.is_empty() {
                names.push("pipeline".to_owned());
            }
            CiState::Failure { checks: names }
        }
        _ => CiState::Pending,
    }
}

impl GitLabClient {
    pub(super) async fn ci(
        &self,
        auth: &ports::ForgeAuth,
        project: &str,
        sha: &str,
    ) -> AppResult<ports::ForgeCi> {
        let list = join_query(
            &Self::api(auth)?,
            &format!("projects/{project}/pipelines"),
            &[("sha", sha), ("per_page", "1")],
        )?;
        let pipelines: Vec<Pipeline> = self.http.get_list(auth, list).await?;
        let Some(pipeline) = pipelines.into_iter().next() else {
            return Ok(ports::ForgeCi {
                state: CiState::None,
                checks: Vec::new(),
            });
        };
        let url = join_query(
            &Self::api(auth)?,
            &format!("projects/{project}/pipelines/{}/jobs", pipeline.id),
            &[("per_page", "100")],
        )?;
        let jobs: Vec<Job> = self.http.get_list(auth, url).await?;
        let state = state_of(&pipeline, &jobs);
        let checks = jobs
            .into_iter()
            .map(|job| ports::ForgeCheck {
                name: job.name,
                url: job.web_url,
                log_ref: ports::ForgeCheckRef {
                    id: job.id.to_string(),
                },
            })
            .collect();
        Ok(ports::ForgeCi { state, checks })
    }

    pub(super) async fn trace_tail(
        &self,
        auth: &ports::ForgeAuth,
        project: &str,
        check: &ports::ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>> {
        if !is_numeric_id(&check.id) {
            return Ok(None);
        }
        let path = format!("projects/{project}/jobs/{}/trace", check.id);
        let url = join_query(&Self::api(auth)?, &path, &[])?;
        let body = self.http.get_optional(auth, url).await?;
        let Some(body) = body.filter(|text| !text.is_empty()) else {
            return Ok(None);
        };
        Ok(Some(tail(&body, max_bytes)))
    }
}
