//! Autonomy hooks and coordinator guidance for [`ReportService`].

use super::format::coordinator_body;
use super::service::ReportService;
use crate::{AutonomyService, UsageService};
use kas_domain::Report;
use std::sync::Arc;

impl ReportService {
    /// Binds autonomy hooks for report submit. Shared across clones.
    pub fn bind_autonomy(&self, autonomy: Arc<AutonomyService>) {
        *crate::services::lock(&self.autonomy) = Some(autonomy);
    }

    /// Binds usage so coordinator handoffs can carry budget hints.
    pub fn bind_usage(&self, usage: Arc<UsageService>) {
        *crate::services::lock(&self.usage) = Some(usage);
    }

    /// Binds the optional reviewer so completed tasks can be queued for review.
    pub fn bind_reviewer(&self, reviewer: Arc<crate::ReviewerService>) {
        *crate::services::lock(&self.reviewer) = Some(Arc::downgrade(&reviewer));
        // Only a weak edge is kept: the reviewer owns the services that call back into it.
        drop(reviewer);
    }

    /// The bound reviewer, or `None` when unbound or already dropped (shutting down).
    pub(super) fn reviewer(&self) -> Option<Arc<crate::ReviewerService>> {
        crate::services::lock(&self.reviewer)
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
    }

    /// Runs report and budget stop checks after a report is stored.
    pub(super) async fn after_submit(&self, report: &Report) {
        let autonomy = crate::services::lock(&self.autonomy).clone();
        let Some(autonomy) = autonomy else {
            return;
        };
        if let Err(err) = autonomy.on_report(report).await {
            tracing::warn!(%err, "autonomy on_report failed");
        }
        if let Err(err) = autonomy.check_budget(report.project(), true).await {
            tracing::warn!(%err, "autonomy check_budget after report failed");
        }
    }

    pub(super) async fn coordinator_report_body(&self, report: &Report) -> String {
        let mut body = coordinator_body(report);
        let autonomy = crate::services::lock(&self.autonomy).clone();
        if let Some(autonomy) = autonomy
            && let Ok(line) = autonomy.guidance(report.project()).await
        {
            body.push('\n');
            body.push_str(line);
        }
        let usage = crate::services::lock(&self.usage).clone();
        if let Some(usage) = usage
            && let Ok(lines) = usage.hint_lines(report.project()).await
        {
            for line in lines {
                body.push('\n');
                body.push_str(&line);
            }
        }
        let reviewer = self.reviewer();
        if let Some(reviewer) = reviewer
            && let Some(line) = reviewer.reviewer_wait_line(report.project()).await
        {
            body.push('\n');
            body.push_str(line);
        }
        body
    }
}
