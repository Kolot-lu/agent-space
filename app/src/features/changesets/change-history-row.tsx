import { Text, View } from "nsh";
import type { Agent, ChangesetDto } from "../../generated";
import { Button, Chip, IconButton, StatusPill } from "../../ui";
import { mapChangeHistory, type HistoryItemLine } from "./change-history-map";

export type ChangeHistoryRowProps = {
  readonly sheet: ChangesetDto;
  readonly agents: readonly Agent[];
  readonly nowMs: number;
  readonly expanded: boolean;
  readonly acting: boolean;
  readonly onToggle: () => void;
  readonly onUndo: () => void;
  readonly onReview: () => void;
};

/**
 * One Change history row: identity, author, status, Undo/Review, expandable items.
 */
export function ChangeHistoryRow(props: ChangeHistoryRowProps) {
  const summary = () =>
    mapChangeHistory(props.sheet, props.agents, props.nowMs);
  return (
    <View
      testID={`change-history-row-${props.sheet.id}`}
      class="min-w-0 overflow-hidden border-b border-border"
    >
      <View class="flex-row flex-wrap items-center gap-x-2 gap-y-1.5 min-w-0 px-3 py-2.5">
        <IconButton
          icon={props.expanded ? "chev-down" : "chev-right"}
          size="sm"
          variant="ghost"
          testID={`change-history-toggle-${props.sheet.id}`}
          accessibilityLabel={`Show items of ${summary().shortId}`}
          onPress={props.onToggle}
        />
        <Text class="w-[60px] flex-none font-mono text-[12px] text-fg-3">
          {summary().shortId}
        </Text>
        <Text class="flex-1 min-w-[120px] truncate text-[13px] leading-[18px] font-medium text-foreground">
          {summary().title}
        </Text>
        <View class="w-[120px] flex-none">
          <Chip
            label={summary().authorLabel}
            icon={summary().authorIcon}
            truncate
            testID={`change-history-author-${props.sheet.id}`}
          />
        </View>
        <Text class="w-16 flex-none text-[12px] text-fg-3 tabular-nums">
          {summary().itemCountLabel}
        </Text>
        <Text class="w-20 flex-none text-[12px] text-fg-3 tabular-nums">
          {summary().when}
        </Text>
        <View class="w-[148px] flex-none min-w-0">
          <StatusPill
            kind={summary().statusKind}
            label={summary().statusLabel}
            testID={`change-history-status-${props.sheet.id}`}
          />
        </View>
        <View class="min-w-[84px] flex-none flex-row items-center justify-end gap-2 ml-auto">
          <If when={summary().canUndo}>
            <Button
              label="Undo"
              icon="history"
              size="sm"
              disabled={props.acting}
              testID={`change-history-undo-${props.sheet.id}`}
              onPress={props.onUndo}
            />
          </If>
          <If when={summary().canReview}>
            <Button
              label="Review"
              size="sm"
              variant="primary"
              testID={`change-history-review-${props.sheet.id}`}
              onPress={props.onReview}
            />
          </If>
        </View>
      </View>
      <If when={props.expanded}>
        <View
          testID={`change-history-items-${props.sheet.id}`}
          class="gap-1 px-3 pb-2.5 pl-[72px]"
        >
          <Each of={[...summary().items]} key="index">
            {(line) => <HistoryItemLineView line={line()} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

function HistoryItemLineView(props: { readonly line: HistoryItemLine }) {
  return (
    <View class="gap-0.5">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">
        {props.line.label}
      </Text>
      <If when={props.line.secretKeys.length > 0}>
        <View class="flex-row flex-wrap gap-1">
          <Each of={[...props.line.secretKeys]} key={(name) => name}>
            {(name) => <Chip label={name()} mono />}
          </Each>
        </View>
      </If>
    </View>
  );
}
