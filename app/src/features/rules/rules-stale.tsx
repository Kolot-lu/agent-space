import { List, Text, View } from "nsh";
import type { StaleRule } from "../../generated";
import { Button, EmptyState, Panel } from "../../ui";
import { deliveredLabel, staleFootnote, staleReasonLabel } from "./rules-copy";
import type { RulesController } from "./rules-controller";

export type RulesStaleProps = {
  readonly controller: RulesController;
};

/**
 * Stale rules: why they look stale, last used, Confirm and Retire.
 */
export function RulesStale(props: RulesStaleProps) {
  const controller = props.controller;
  return (
    <View testID="rules-stale" class="flex-1 min-h-0 px-5 pb-4 gap-2">
      <If when={controller.stale().length === 0}>
        <EmptyState
          testID="rules-empty-stale"
          title="No stale rules"
          description="Rules that have gone unused or whose scope is gone show up here."
        />
      </If>
      <If when={controller.stale().length > 0}>
        <Panel class="flex-1 min-h-0 overflow-hidden">
          <StaleHeader />
          <List
            each={[...controller.stale()]}
            keyExtractor={(row: StaleRule) => row.id}
            estimatedItemSize={68}
            testID="rules-stale-list"
            class="flex-1"
            accessibilityLabel="Stale rules"
          >
            {(row) => (
              <StaleRow controller={controller} row={row()} />
            )}
          </List>
        </Panel>
        <Text testID="rules-stale-footnote" class="text-[12px] text-fg-3">
          {staleFootnote()}
        </Text>
      </If>
    </View>
  );
}

function StaleHeader() {
  return (
    <View class="flex-row items-center px-2.5 py-1.5 border-b border-border bg-surface-2">
      <Text class="flex-[1.6] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Rule
      </Text>
      <Text class="flex-[1.6] min-w-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Why it looks stale
      </Text>
      <Text class="w-[110px] shrink-0 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Last used
      </Text>
      <Text class="w-[160px] shrink-0 text-[11px] text-fg-3"> </Text>
    </View>
  );
}

function StaleRow(props: {
  readonly controller: RulesController;
  readonly row: StaleRule;
}) {
  const last = () => {
    const match = props.controller
      .active()
      .find((rule) => rule.record_id === props.row.id);
    return deliveredLabel(match?.last_matched_at, props.controller.nowMs());
  };
  return (
    <View
      testID={`rules-stale-${props.row.id}`}
      class="flex-row items-center px-2.5 py-2 border-b border-border gap-2"
    >
      <Text class="flex-[1.6] min-w-0 text-[13px] leading-[17px] text-foreground">
        {props.row.title}
      </Text>
      <View class="flex-[1.6] min-w-0 gap-0.5">
        <Each of={props.row.reasons}>
          {(reason) => (
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {staleReasonLabel(reason())}
            </Text>
          )}
        </Each>
      </View>
      <Text class="w-[110px] shrink-0 text-[12px] text-fg-3">{last()}</Text>
      <View class="w-[160px] shrink-0 flex-row gap-1.5">
        <Button
          label="Confirm"
          size="sm"
          testID={`rules-confirm-${props.row.id}`}
          onPress={() => void props.controller.confirm(props.row.id)}
        />
        <Button
          label="Retire"
          size="sm"
          variant="dangerOutline"
          testID={`rules-stale-retire-${props.row.id}`}
          onPress={() => props.controller.askReason("retire", props.row.id)}
        />
      </View>
    </View>
  );
}
