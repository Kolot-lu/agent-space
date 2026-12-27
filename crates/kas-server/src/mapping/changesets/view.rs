//! Onboarding findings and project-settings view mapping.

use super::author_out;
use crate::mapping::agent::model_choice;
use crate::mapping::autonomy::autonomy;
use crate::mapping::rules_import::rule_format_out;
use crate::mapping::time::unix_millis;
use kas_app::{
    ChangesetBrief, ProjectSettingsView, RepoView, RoleModelSource, RoleModelView, RuleCounts,
    SecretNameView, SettingsSection,
};
use kas_domain::{EnvSkipReason, IconFormat, IconFound, RepoFindings, RepoId, StackKind};
use kas_protocol::{
    self as wire, ChangesetBriefDto, OnboardingEnvFileDto, OnboardingEnvSkipReasonDto,
    OnboardingFindingsDto, OnboardingIconDto, OnboardingIconFormatDto, OnboardingPlanFileDto,
    OnboardingRuleFileDto, OnboardingRunDto, OnboardingStackItemDto, OnboardingStackKindDto,
    ProjectSettingsDto, RepoOnboardingFindingsDto, RepoSettingsViewDto, RoleModelSourceDto,
    RoleModelViewDto, RuleCountsDto, SecretNameViewDto, SettingsAutonomyDto, SettingsSectionDto,
};

/// Maps stored onboarding findings onto the wire DTO.
#[must_use]
pub(crate) fn findings(
    id: kas_domain::ChangesetId,
    rows: &[(RepoId, RepoFindings)],
) -> OnboardingFindingsDto {
    OnboardingFindingsDto {
        id: wire::ChangesetId::new(id.to_string()),
        repos: rows
            .iter()
            .map(|(repo, found)| repo_findings(*repo, found))
            .collect(),
    }
}

/// Maps a settings section from the wire. Missing means [`SettingsSection::All`].
#[must_use]
pub(crate) fn section_in(section: Option<SettingsSectionDto>) -> SettingsSection {
    match section.unwrap_or(SettingsSectionDto::All) {
        SettingsSectionDto::All => SettingsSection::All,
        SettingsSectionDto::Roles => SettingsSection::Roles,
        SettingsSectionDto::Autonomy => SettingsSection::Autonomy,
        SettingsSectionDto::Rules => SettingsSection::Rules,
        SettingsSectionDto::Secrets => SettingsSection::Secrets,
        SettingsSectionDto::Repos => SettingsSection::Repos,
        SettingsSectionDto::Changesets => SettingsSection::Changesets,
    }
}

/// Maps a project settings view onto the wire DTO.
#[must_use]
pub(crate) fn settings_view(view: &ProjectSettingsView) -> ProjectSettingsDto {
    ProjectSettingsDto {
        roles: view
            .roles
            .as_ref()
            .map(|rows| rows.iter().map(role_view).collect()),
        autonomy: view.autonomy.as_ref().map(autonomy_view),
        rules: view.rules.map(rule_counts),
        secrets: view
            .secrets
            .as_ref()
            .map(|rows| rows.iter().map(secret_name).collect()),
        repos: view
            .repos
            .as_ref()
            .map(|rows| rows.iter().map(repo_view).collect()),
        open_changesets: view
            .open_changesets
            .as_ref()
            .map(|rows| rows.iter().map(brief).collect()),
    }
}

fn repo_findings(repo: RepoId, found: &RepoFindings) -> RepoOnboardingFindingsDto {
    RepoOnboardingFindingsDto {
        repo: wire::RepoId::new(repo.to_string()),
        stack: found.stack.iter().map(stack_item).collect(),
        rule_files: found
            .rule_files
            .iter()
            .map(|file| OnboardingRuleFileDto {
                path: file.path.to_string_lossy().into_owned(),
                format: file.format.map(rule_format_out),
            })
            .collect(),
        env_files: found
            .env_files
            .iter()
            .map(|file| OnboardingEnvFileDto {
                path: file.path.to_string_lossy().into_owned(),
                env: file.env.clone(),
                example: file.example,
                keys: file.keys.clone(),
                empty_keys: file.empty_keys.clone(),
                skipped_lines: file.skipped_lines,
                offered: file.offered,
                skip_reason: file.skip_reason.map(env_skip_out),
            })
            .collect(),
        plan_files: found
            .plan_files
            .iter()
            .map(|file| OnboardingPlanFileDto {
                path: file.path.to_string_lossy().into_owned(),
                score: file.score,
                headings: file.headings,
                checkboxes: file.checkboxes,
            })
            .collect(),
        icons: found.icons.iter().map(icon_out).collect(),
        truncated: found.truncated,
    }
}

/// Maps the latest onboarding run onto the wire DTO.
#[must_use]
pub(crate) fn onboarding_run(run: &kas_app::ports::OnboardingRun) -> OnboardingRunDto {
    OnboardingRunDto {
        changeset: wire::ChangesetId::new(run.changeset.to_string()),
        ran_at_ms: unix_millis(run.at),
    }
}

fn env_skip_out(reason: EnvSkipReason) -> OnboardingEnvSkipReasonDto {
    match reason {
        EnvSkipReason::Example => OnboardingEnvSkipReasonDto::Example,
        EnvSkipReason::NoKeys => OnboardingEnvSkipReasonDto::NoKeys,
        EnvSkipReason::InvalidKeys => OnboardingEnvSkipReasonDto::InvalidKeys,
        EnvSkipReason::InvalidEnv => OnboardingEnvSkipReasonDto::InvalidEnv,
        EnvSkipReason::AlreadyImported => OnboardingEnvSkipReasonDto::AlreadyImported,
        EnvSkipReason::EmptyValues => OnboardingEnvSkipReasonDto::EmptyValues,
    }
}

fn icon_out(icon: &IconFound) -> OnboardingIconDto {
    OnboardingIconDto {
        path: icon.path.to_string_lossy().into_owned(),
        format: match icon.format {
            IconFormat::Png => OnboardingIconFormatDto::Png,
            IconFormat::Jpeg => OnboardingIconFormatDto::Jpeg,
            IconFormat::Svg => OnboardingIconFormatDto::Svg,
            IconFormat::Ico => OnboardingIconFormatDto::Ico,
        },
        usable: icon.usable(),
    }
}

fn stack_item(item: &kas_domain::StackItem) -> OnboardingStackItemDto {
    OnboardingStackItemDto {
        kind: stack_kind(item.kind),
        manifest: item.manifest.to_string_lossy().into_owned(),
        name: item.name.clone(),
    }
}

fn stack_kind(kind: StackKind) -> OnboardingStackKindDto {
    match kind {
        StackKind::Rust => OnboardingStackKindDto::Rust,
        StackKind::Node => OnboardingStackKindDto::Node,
        StackKind::Python => OnboardingStackKindDto::Python,
        StackKind::Go => OnboardingStackKindDto::Go,
        StackKind::JavaKotlin => OnboardingStackKindDto::JavaKotlin,
        StackKind::Swift => OnboardingStackKindDto::Swift,
        StackKind::Ruby => OnboardingStackKindDto::Ruby,
        StackKind::Php => OnboardingStackKindDto::Php,
        StackKind::Dotnet => OnboardingStackKindDto::Dotnet,
    }
}

fn role_view(view: &RoleModelView) -> RoleModelViewDto {
    RoleModelViewDto {
        role: view.role.as_str().to_owned(),
        choice: view.choice.as_ref().map(model_choice),
        source: match view.source {
            RoleModelSource::Override => RoleModelSourceDto::Override,
            RoleModelSource::Default => RoleModelSourceDto::Default,
        },
    }
}

fn autonomy_view(snapshot: &kas_app::AutonomySnapshot) -> SettingsAutonomyDto {
    let (policy, state, tokens_used, minutes_used) = autonomy(snapshot);
    SettingsAutonomyDto {
        policy,
        state,
        tokens_used,
        minutes_used,
    }
}

fn rule_counts(counts: RuleCounts) -> RuleCountsDto {
    RuleCountsDto {
        active: counts.active,
        proposed: counts.proposed,
    }
}

fn secret_name(view: &SecretNameView) -> SecretNameViewDto {
    SecretNameViewDto {
        name: view.name.as_str().to_owned(),
        repo: view.repo.map(|id| wire::RepoId::new(id.to_string())),
        env: view.env.as_str().to_owned(),
        description: view.description.clone(),
    }
}

fn repo_view(view: &RepoView) -> RepoSettingsViewDto {
    RepoSettingsViewDto {
        id: wire::RepoId::new(view.id.to_string()),
        name: view.name.clone(),
        path: view.path.to_string_lossy().into_owned(),
        roles: view.roles.clone(),
        primary: view.primary,
        readers: view.readers.clone(),
        denied: view.denied.clone(),
        remote: view.remote.clone(),
    }
}

fn brief(row: &ChangesetBrief) -> ChangesetBriefDto {
    ChangesetBriefDto {
        id: wire::ChangesetId::new(row.id.to_string()),
        reason: row.reason.clone(),
        author: author_out(&row.author),
        created_at: unix_millis(row.created_at),
        applied: row.applied,
        pending: row.pending,
        failed: row.failed,
    }
}
