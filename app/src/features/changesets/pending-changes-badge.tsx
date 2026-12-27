import { cleanup, computed, effect, signal, untracked } from "nsh";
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
  // Reports are keyed by the project they came from, so a project switch shows
  // zero until the new report arrives without writing a signal inside the effect.
  const report = signal<{
    readonly projectId: ProjectId;
    readonly count: number;
    readonly firstId: string | null;
  } | null>(null);
  const current = computed(() => {
    const projectId = props.projectId ?? null;
    const last = report();
    return props.client != null && projectId != null && last?.projectId === projectId
      ? last
      : null;
  });
  const count = () => current()?.count ?? 0;
  const firstId = () => current()?.firstId ?? null;
  const testID = () => props.testID ?? "top-bar-pending-changes";

  const shownClient = computed(() => props.client ?? null);
  const shownProject = computed(() => props.projectId ?? null);
  effect(() => {
    const client = shownClient();
    const projectId = shownProject();
    if (client == null || projectId == null) {
      return;
    }
    const stop = bindPendingChanges(client, projectId, (next) => {
      report.set({ projectId, count: next.count, firstId: next.firstId });
    });
    cleanup(stop);
  });

  return (
    <If when={count() > 0}>
      <NshButton
        testID={testID()}
        accessibilityLabel={pendingChangesLabel(count())}
        onPress={() => {
          const id = untracked(firstId);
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
