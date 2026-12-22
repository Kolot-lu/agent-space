import type {
  Event,
  ForgeAccountDto,
  ForgeLinkDto,
  ForgeSettingsDto,
  ForgeViewDto,
  ProjectId,
  RepoId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Settings, repository mapping and links of a project (`get_forge`). */
export async function getForge(
  client: DaemonClient,
  project: ProjectId,
): Promise<ForgeViewDto> {
  const outcome = await client.request({ type: "get_forge", project });
  return expectOutput(outcome, "forge", "get_forge").view;
}

/** Replaces the project's forge settings; a new connection is verified (`set_forge`). */
export async function setForge(
  client: DaemonClient,
  project: ProjectId,
  settings: ForgeSettingsDto,
): Promise<ForgeViewDto> {
  const outcome = await client.request({ type: "set_forge", project, settings });
  return expectOutput(outcome, "forge", "set_forge").view;
}

/** Account and token scopes the forge reports (`verify_forge`). */
export async function verifyForge(
  client: DaemonClient,
  project: ProjectId,
): Promise<ForgeAccountDto> {
  const outcome = await client.request({ type: "verify_forge", project });
  return expectOutput(outcome, "forge_account", "verify_forge").account;
}

/** Removes the connection; links stay (`disconnect_forge`). */
export async function disconnectForge(
  client: DaemonClient,
  project: ProjectId,
): Promise<ForgeViewDto> {
  const outcome = await client.request({ type: "disconnect_forge", project });
  return expectOutput(outcome, "forge", "disconnect_forge").view;
}

/** Runs one forge poll cycle now (`sync_forge_now`). */
export async function syncForgeNow(
  client: DaemonClient,
  project: ProjectId,
): Promise<void> {
  const outcome = await client.request({ type: "sync_forge_now", project });
  expectOutput(outcome, "done", "sync_forge_now");
}

export type ForgeChangedHandler = (
  project: ProjectId,
  link: ForgeLinkDto,
) => void;

/** Subscribes to `forge_changed`. Returns an unsubscribe function. */
export function onForgeChanged(
  client: DaemonClient,
  handler: ForgeChangedHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "forge_changed") {
      handler(event.project, event.link);
    }
  });
}

/** Host name per repository whose approvals open pull requests; empty when PR mode is off. */
export type PrModeRepos = ReadonlyMap<RepoId, string>;

/** Repositories mapped to the connected host while "open a pull request on approve" is on. */
export function prModeRepos(view: ForgeViewDto): PrModeRepos {
  const connection = view.settings.connection;
  const modes = new Map<RepoId, string>();
  if (connection == null || !view.settings.pr_on_approve) {
    return modes;
  }
  const host = connection.kind === "github" ? "GitHub" : "GitLab";
  for (const repo of view.repos) {
    if (repo.slug != null) {
      modes.set(repo.repo, host);
    }
  }
  return modes;
}

/** Copy shown beside a repository whose merge checks run on the host. */
export function prModeNote(host: string): string {
  return `PR mode: merge checks run on ${host}`;
}

/** Loads {@link prModeRepos}; an unreachable or old daemon means no PR mode. */
export async function loadPrModeRepos(
  client: DaemonClient,
  project: ProjectId,
): Promise<PrModeRepos> {
  try {
    return prModeRepos(await getForge(client, project));
  } catch {
    return new Map();
  }
}
