import { Text, View, cleanup, computed, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { ChangesetDto, ProjectId } from "../../generated";
import { EmptyState, ListItem, StatusPill } from "../../ui";
import { bindOpenChangesets } from "./bind-pending-changes";
import { pendingChangesLabel, pendingItemCount } from "./change-item-map";
import { ChangesetReviewScreen } from "./changeset-review-screen";
import { selectChangeset, selectedChangesetId } from "./review-route";

/** One line under the page title: how this page differs from Messages. */
export const CHANGES_SUBTITLE =
  "Settings, secrets and access changes waiting for your decision. Agents talk to each other in Messages.";

export type ChangesPageProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  /** Leaves the page (back to the Feed). */
  readonly onClose: () => void;
};

/**
 * Project Changes page: open changesets, the picked one under review. Opening a changeset
 * from the top bar, a message or the history picks it.
 */
export function ChangesPage(props: ChangesPageProps) {
  const report = signal<{
    readonly project: ProjectId;
    readonly sheets: readonly ChangesetDto[];
  } | null>(null);
  // By value: a saved project must not read the changesets again.
  const projectId = computed(() => props.project);
  const shownClient = computed(() => props.client);
  effect(() => {
    const project = projectId();
    const stop = bindOpenChangesets(shownClient(), project, (sheets) => {
      report.set({ project, sheets });
    });
    cleanup(stop);
  });
  const sheets = computed(() => {
    const last = report();
    return last != null && last.project === props.project ? last.sheets : null;
  });
  const waiting = computed(() =>
    (sheets() ?? []).filter((sheet) => pendingItemCount(sheet.items) > 0),
  );
  const shown = computed(
    () => selectedChangesetId(props.project) ?? waiting()[0]?.id ?? null,
  );

  const header = (
    <View class="gap-3">
      <View class="gap-1">
        <Text
          testID="changes-page-title"
          class="text-[20px] leading-[26px] font-semibold text-foreground"
        >
          Changes
        </Text>
        <Text testID="changes-page-subtitle" class="text-[13px] leading-[18px] text-muted-foreground">
          {CHANGES_SUBTITLE}
        </Text>
      </View>
      <If when={waiting().length > 1}>
        <View testID="changes-page-list" class="gap-1">
          <Each of={waiting()} key={(sheet) => sheet.id}>
            {(sheet) => (
              <ListItem
                title={sheet().reason}
                selected={sheet().id === shown()}
                testID={`changes-page-item-${sheet().id}`}
                trailing={
                  <StatusPill
                    kind="waiting"
                    label={pendingChangesLabel(pendingItemCount(sheet().items))}
                  />
                }
                onPress={() => selectChangeset(sheet().id, props.project)}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );

  return (
    <View testID="changes-page-root" class="flex-1 min-w-0">
      <If
        when={shown()}
        else={
          <View class="flex-1 px-6 py-5 gap-3">
            {header}
            <EmptyState
              testID="changes-page-empty"
              title={sheets() == null ? "Loading changes…" : "Nothing waiting for your decision"}
              description="Agents' proposals that need your approval show up here."
            />
          </View>
        }
      >
        {(id) => (
          <ChangesetReviewScreen
            client={props.client}
            project={props.project}
            changeset={id()}
            title="Proposal"
            header={header}
            onClose={props.onClose}
          />
        )}
      </If>
    </View>
  );
}
