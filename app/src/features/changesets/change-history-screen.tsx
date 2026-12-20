import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { EmptyState, LoadingIndicator, Panel } from "../../ui";
import { createHistoryController } from "./change-history-controller";
import { ChangeHistoryRow } from "./change-history-row";
import { PendingChangesBadge } from "./pending-changes-badge";
import { openChangesetReview } from "./review-route";

export type ChangeHistoryScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly nowMs?: () => number;
};

/**
 * Project settings → Change history: every changeset, newest first.
 */
export function ChangeHistoryScreen(props: ChangeHistoryScreenProps) {
  const history = createHistoryController({
    client: () => props.client,
    project: () => props.project.id,
  });
  const nowMs = () => props.nowMs?.() ?? Date.now();

  return (
    <View testID="change-history-root" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <View class="w-full max-w-[1040px] gap-4">
          <View class="flex-row flex-wrap items-start gap-3">
            <View class="flex-1 min-w-[240px] gap-1">
              <Text
                testID="change-history-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Change history
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                {`Every change to ${props.project.name}’s setup, grouped as changesets. Undo reverts all items of a changeset.`}
              </Text>
            </View>
            <PendingChangesBadge
              client={props.client}
              projectId={props.project.id}
              testID="change-history-pending"
            />
          </View>
          <If when={history.loading() && history.sheets().length === 0}>
            <LoadingIndicator
              testID="change-history-loading"
              label="Loading changes"
            />
          </If>
          <If when={history.error() != null && history.error() !== ""}>
            <Text
              testID="change-history-error"
              class="text-[13px] text-destructive"
            >
              {history.error()}
            </Text>
          </If>
          <If
            when={
              !history.loading() &&
              history.sheets().length === 0 &&
              (history.error() == null || history.error() === "")
            }
          >
            <EmptyState
              testID="change-history-empty"
              title="No changes yet"
              description="Settings changes for this project will show up here."
            />
          </If>
          <If when={history.sheets().length > 0}>
            <Panel testID="change-history-list" class="overflow-hidden">
              <Each of={[...history.sheets()]} key={(sheet) => sheet.id}>
                {(sheet) => (
                  <ChangeHistoryRow
                    sheet={sheet()}
                    agents={history.agents()}
                    nowMs={nowMs()}
                    expanded={history.isExpanded(sheet().id)}
                    acting={history.acting()}
                    onToggle={() => history.toggle(sheet().id)}
                    onUndo={() => void history.undo(sheet().id)}
                    onReview={() => openChangesetReview(sheet().id)}
                  />
                )}
              </Each>
            </Panel>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
