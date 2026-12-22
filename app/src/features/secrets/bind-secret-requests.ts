import { listChangesets, type DaemonClient } from "../../api";
import type { ChangesetDto, ProjectId } from "../../generated";

export type SecretRequestCount = {
  readonly count: number;
};

/** Counts pending SetSecretRoles items for the Secrets nav badge. */
export function bindSecretRequests(
  client: DaemonClient,
  project: ProjectId,
  onChange: (next: SecretRequestCount) => void,
): () => void {
  let alive = true;
  const reload = async (): Promise<void> => {
    try {
      const sheets = await listChangesets(client, project, true, 50);
      if (alive) {
        onChange({ count: countSecretRequests(sheets) });
      }
    } catch {
      if (alive) {
        onChange({ count: 0 });
      }
    }
  };
  const unsub = client.subscribe((event) => {
    if (event.type === "changeset_changed" && event.project === project) {
      void reload();
    }
  });
  void reload();
  return () => {
    alive = false;
    unsub();
  };
}

function countSecretRequests(sheets: readonly ChangesetDto[]): number {
  let count = 0;
  for (const sheet of sheets) {
    for (const item of sheet.items) {
      if (item.status === "pending" && item.kind.type === "set_secret_roles") {
        count += 1;
      }
    }
  }
  return count;
}
