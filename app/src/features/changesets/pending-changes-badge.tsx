import { cleanup, effect, signal, untracked } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";
import { StatusPill } from "../../ui";
import { bindPendingChanges } from "./bind-pending-changes";
import { pendingChangesLabel } from "./change-item-map";
import { openChangesetReview } from "./review-route";

export type PendingChangesBadgeProps = {
  readonly client: DaemonClient | null | undefined;
  readonly projectId: ProjectId | null | undefined;
  readonly testID?: string;
};

/**
 * Pressable waiting pill: pending items across open changesets. Hidden at zero.
 */
export function PendingChangesBadge(props: PendingChangesBadgeProps) {
  const count = signal(0);
  const firstId = signal<string | null>(null);
  const testID = () => props.testID ?? "top-bar-pending-changes";

  effect(() => {
    const client = props.client ?? null;
    const projectId = props.projectId ?? null;
    count.set(0);
    firstId.set(null);
    if (client == null || projectId == null) {
      return;
    }
    const stop = bindPendingChanges(client, projectId, (next) => {
      count.set(next.count);
      firstId.set(next.firstId);
    });
    cleanup(stop);
  });

  return (
    <If when={count() > 0}>
      <NshButton
        testID={testID()}
        accessibilityLabel={pendingChangesLabel(count())}
        onPress={() => {
          const id = untracked(() => firstId());
          if (id != null) {
            openChangesetReview(id);
          }
        }}
        class="self-start rounded-(--radius-pill) hover:brightness-110 active:brightness-90 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
      >
        <StatusPill kind="waiting" label={pendingChangesLabel(count())} />
      </NshButton>
    </If>
  );
}
