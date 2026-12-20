import { listChangesets, type DaemonClient } from "../../api";
import type { ChangesetDto, ChangesetId, ProjectId } from "../../generated";
import { pendingItemCount } from "./change-item-map";

export type PendingChanges = {
  readonly count: number;
  readonly firstId: ChangesetId | null;
};

const PENDING_LIMIT = 50;

/**
 * Loads open changesets, reports the pending item count and the first pending
 * changeset, and reloads on `changeset_changed` for `project`.
 */
export function bindPendingChanges(
  client: DaemonClient,
  project: ProjectId,
  onChange: (next: PendingChanges) => void,
): () => void {
  let alive = true;
  const load = () => {
    void listChangesets(client, project, true, PENDING_LIMIT).then(
      (sheets) => {
        if (!alive) {
          return;
        }
        onChange(summarizePending(sheets));
      },
      () => {
        if (!alive) {
          return;
        }
        onChange({ count: 0, firstId: null });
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

function summarizePending(sheets: readonly ChangesetDto[]): PendingChanges {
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
