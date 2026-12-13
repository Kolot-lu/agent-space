//! Doctor report DTOs.

use kas_app::{DoctorReport as AppDoctorReport, ProviderHealth, ToolHealth};
use kas_protocol::{DoctorReport, ProviderCheck, ToolCheck};

/// Maps an application doctor report onto the wire DTO.
#[must_use]
pub(crate) fn doctor_report(report: &AppDoctorReport) -> DoctorReport {
    DoctorReport {
        providers: report.providers.iter().map(provider_check).collect(),
        tools: report.tools.iter().map(tool_check).collect(),
    }
}

fn provider_check(health: &ProviderHealth) -> ProviderCheck {
    ProviderCheck {
        provider: health.provider.as_str().to_owned(),
        installed: health.installed,
        version: health.version.clone(),
        logged_in: health.logged_in,
        problems: health.problems.clone(),
        fix_hint: health.fix_hint.clone(),
    }
}

fn tool_check(tool: &ToolHealth) -> ToolCheck {
    ToolCheck {
        name: tool.name.clone(),
        installed: tool.installed,
        version: tool.version.clone(),
        fix_hint: tool.fix_hint.clone(),
    }
}
