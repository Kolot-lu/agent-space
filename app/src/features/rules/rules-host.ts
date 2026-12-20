import type { DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";

export type RulesDaemonHost = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
};

/** Open daemon client and project, or null when the screen is not ready. */
export function rulesSession(
  host: RulesDaemonHost,
): { client: DaemonClient; projectId: ProjectId } | null {
  const client = host.getClient();
  const projectId = host.getProjectId();
  if (client == null || projectId == null) {
    return null;
  }
  return { client, projectId };
}
