import { listChangesets, type DaemonClient } from "../../api";
import type { ChangesetDto, ChangesetId, ProjectId } from "../../generated";
import { pendingItemCount } from "./change-item-map";

export type PendingChanges = {
  readonly count: number;
  readonly firstId: ChangesetId | null;
};

const PENDING_LIMIT = 50;

/**
 * Loads open changesets and reloads on `changeset_changed` for `project`.
 * Errors report an empty list.
 */
export function bindOpenChangesets(
  client: DaemonClient,
  project: ProjectId,
  onChange: (sheets: readonly ChangesetDto[]) => void,
): () => void {
  let alive = true;
  const load = () => {
    void listChangesets(client, project, true, PENDING_LIMIT).then(
      (sheets) => {
        if (alive) {
          onChange(sheets);
        }
      },
      () => {
        if (alive) {
          onChange([]);
        }
      },
    );
  };
  load();
  const unsubscribe = client.subscribe((event) => {
    if (event.type === "changeset_changed" && event.project === project) {
      load();
    }
  });
  return () => {
    alive = false;
    unsubscribe();
  };
}

/**
 * Reports the pending item count and the first pending changeset of `project`.
 */
export function bindPendingChanges(
  client: DaemonClient,
  project: ProjectId,
  onChange: (next: PendingChanges) => void,
): () => void {
  return bindOpenChangesets(client, project, (sheets) => onChange(summarizePending(sheets)));
}

/** Pending item count and the first changeset with pending items. */
export function summarizePending(sheets: readonly ChangesetDto[]): PendingChanges {
  const count = sheets.reduce(
    (sum, sheet) => sum + pendingItemCount(sheet.items),
    0,
  );
  const withPending = sheets.find(
    (sheet) => pendingItemCount(sheet.items) > 0,
  );
  return {
    count,
    firstId: withPending?.id ?? sheets[0]?.id ?? null,
  };
}
