import type {
  ChangeKindDto,
  ChangesetDto,
  ChangesetId,
  OnboardingFindingsDto,
  OnboardingRunDto,
  ProjectId,
  ProjectSettingsDto,
  SettingsSectionDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Newest changesets of a project (`list_changesets`).
 */
export async function listChangesets(
  client: DaemonClient,
  project: ProjectId,
  openOnly: boolean,
  limit: number,
): Promise<ChangesetDto[]> {
  const outcome = await client.request({
    type: "list_changesets",
    project,
    open_only: openOnly,
    limit,
  });
  return expectOutput(outcome, "changesets", "list_changesets").changesets;
}

/**
 * Loads one changeset of `project` (`get_changeset`).
 */
export async function getChangeset(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "get_changeset",
    project,
    id,
  });
  return expectOutput(outcome, "changeset", "get_changeset").changeset;
}

/**
 * Proposes settings changes as the user (`propose_changes`).
 */
export async function proposeChanges(
  client: DaemonClient,
  project: ProjectId,
  reason: string,
  items: ChangeKindDto[],
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "propose_changes",
    project,
    reason,
    items,
  });
  return expectOutput(outcome, "changeset", "propose_changes").changeset;
}

/**
 * Approves one Pending item, or every Pending item (`approve_change`).
 */
export async function approveChange(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
  index?: number,
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "approve_change",
    project,
    id,
    ...(index != null ? { index } : {}),
  });
  return expectOutput(outcome, "changeset", "approve_change").changeset;
}

/**
 * Rejects one Pending item, or every Pending item (`reject_change`).
 */
export async function rejectChange(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
  index?: number,
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "reject_change",
    project,
    id,
    ...(index != null ? { index } : {}),
  });
  return expectOutput(outcome, "changeset", "reject_change").changeset;
}

/**
 * Retries a Failed item (`retry_change`).
 */
export async function retryChange(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
  index: number,
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "retry_change",
    project,
    id,
    index,
  });
  return expectOutput(outcome, "changeset", "retry_change").changeset;
}

/**
 * Undoes one Applied item, or every undoable item (`undo_change`).
 */
export async function undoChange(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
  index?: number,
): Promise<ChangesetDto> {
  const outcome = await client.request({
    type: "undo_change",
    project,
    id,
    ...(index != null ? { index } : {}),
  });
  return expectOutput(outcome, "changeset", "undo_change").changeset;
}

/**
 * Starts onboarding for a project (`onboard_project`).
 */
export async function onboardProject(
  client: DaemonClient,
  project: ProjectId,
): Promise<OnboardingFindingsDto> {
  const outcome = await client.request({
    type: "onboard_project",
    project,
  });
  return expectOutput(outcome, "onboarding", "onboard_project").findings;
}

/**
 * Latest onboarding run of a project, or null when it never ran (`get_onboarding_status`).
 */
export async function getOnboardingStatus(
  client: DaemonClient,
  project: ProjectId,
): Promise<OnboardingRunDto | null> {
  const outcome = await client.request({
    type: "get_onboarding_status",
    project,
  });
  return expectOutput(outcome, "onboarding_status", "get_onboarding_status").last;
}

/**
 * Loads stored onboarding findings (`get_onboarding_findings`).
 */
export async function getOnboardingFindings(
  client: DaemonClient,
  project: ProjectId,
  id: ChangesetId,
): Promise<OnboardingFindingsDto> {
  const outcome = await client.request({
    type: "get_onboarding_findings",
    project,
    id,
  });
  return expectOutput(outcome, "onboarding_findings", "get_onboarding_findings")
    .findings;
}

/**
 * Reads the project settings snapshot (`get_project_settings`).
 */
export async function getProjectSettings(
  client: DaemonClient,
  project: ProjectId,
  section?: SettingsSectionDto,
): Promise<ProjectSettingsDto> {
  const outcome = await client.request({
    type: "get_project_settings",
    project,
    ...(section != null ? { section } : {}),
  });
  return expectOutput(outcome, "project_settings", "get_project_settings")
    .settings;
}
