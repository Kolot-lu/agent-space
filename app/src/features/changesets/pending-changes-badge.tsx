import { cleanup, effect, signal, untracked } from "nsh";
import { Button as NshButton } from "nsh/base";
import { listChangesets, type DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";
import { StatusPill } from "../../ui";
import { pendingChangesLabel, pendingItemCount } from "./change-item-map";
import { openChangesetReview } from "./review-route";

export type PendingChangesBadgeProps = {
  readonly client: DaemonClient | null | undefined;
  readonly projectId: ProjectId | null | undefined;
};

/**
 * Top-bar badge: pending items across open changesets. Hidden at zero.
 */
export function PendingChangesBadge(props: PendingChangesBadgeProps) {
  const count = signal(0);
  const firstId = signal<string | null>(null);

  async function load(
    client: DaemonClient,
    projectId: ProjectId,
  ): Promise<void> {
    try {
      const sheets = await listChangesets(client, projectId, true, 50);
      const pending = sheets.reduce(
        (sum, sheet) => sum + pendingItemCount(sheet.items),
        0,
      );
      count.set(pending);
      const withPending = sheets.find(
        (sheet) => pendingItemCount(sheet.items) > 0,
      );
      firstId.set(withPending?.id ?? sheets[0]?.id ?? null);
    } catch {
      count.set(0);
      firstId.set(null);
    }
  }

  effect(() => {
    const client = props.client ?? null;
    const projectId = props.projectId ?? null;
    count.set(0);
    firstId.set(null);
    if (client == null || projectId == null) {
      return;
    }
    void load(client, projectId);
    const unsubscribe = client.subscribe((event) => {
      if (event.type === "changeset_changed" && event.project === projectId) {
        void load(client, projectId);
      }
    });
    cleanup(() => unsubscribe());
  });

  return (
    <If when={count() > 0}>
      <NshButton
        testID="top-bar-pending-changes"
        accessibilityLabel={pendingChangesLabel(count())}
        onPress={() => {
          const id = untracked(() => firstId());
          if (id != null) {
            openChangesetReview(id);
          }
        }}
        class="self-start rounded-(--radius-pill) hover:brightness-110 active:brightness-90 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
      >
        <StatusPill
          kind="waiting"
          label={pendingChangesLabel(count())}
        />
      </NshButton>
    </If>
  );
}
