import { Scroll, Text, View } from "nsh";
import type { MemoryHit, MemoryRecordView, RecordVersion } from "../../api";
import { Button, Chip, EmptyState, Icon, TextInput } from "../../ui";
import { writtenByLine } from "./record-author";
import { kindIcon, kindLabel } from "./record-kinds";
import type { RecordsController } from "./records-controller";
import { formatRelativeTime } from "./format";

export type MemoryInspectorProps = {
  readonly controller: RecordsController;
};

/**
 * Right-hand inspector: record detail with history, or a symbol/summary hit.
 */
export function MemoryInspector(props: MemoryInspectorProps) {
  const controller = props.controller;
  const hit = () => controller.selectedHit();
  const record = () => controller.record();
  const noRecords = () =>
    controller.results() != null &&
    controller.query().trim() === "" &&
    controller.hits().length === 0;

  return (
    <View
      testID="memory-inspector"
      accessibilityLabel="Record detail"
      class="w-[360px] flex-none flex-col min-h-0 border-l border-border bg-surface px-4 py-4"
    >
      <If when={hit() == null && !noRecords()}>
        <EmptyState
          testID="memory-inspector-empty"
          title="Select a result"
          description="Its details and history appear here."
        />
      </If>
      <If when={hit() != null && record() == null && (hit()?.record_id == null || hit()?.record_id === "")}>
        <SymbolInspector hit={hit()!} />
      </If>
      <If when={record() != null}>
        <RecordInspector controller={controller} record={record()!} />
      </If>
      <If when={controller.recordError() != null}>
        <Text testID="memory-record-error" class="text-[13px] text-destructive">
          {controller.recordError() ?? ""}
        </Text>
      </If>
    </View>
  );
}

function SymbolInspector(props: { readonly hit: MemoryHit }) {
  return (
    <View testID="memory-inspector-hit" class="gap-3.5">
      <Chip
        label={kindLabel(props.hit.kind)}
        icon={kindIcon(props.hit.kind)}
      />
      <Text
        class={[
          "text-[15px] leading-[20px] font-semibold text-foreground",
          props.hit.kind === "symbol" ? "font-mono" : "",
        ].join(" ")}
      >
        {props.hit.title}
      </Text>
      <Text class="text-[13px] leading-[18px] text-foreground">
        {props.hit.snippet}
      </Text>
      <If when={props.hit.path != null && props.hit.path !== ""}>
        <InspectorField label="Source" value={props.hit.path ?? ""} mono />
      </If>
    </View>
  );
}

function RecordInspector(props: {
  readonly controller: RecordsController;
  readonly record: MemoryRecordView;
}) {
  const controller = props.controller;
  return (
    <Scroll class="flex-1 min-h-0">
      <View class="gap-3.5">
        <View class="flex-row items-center gap-1.5">
          <Chip
            label={kindLabel(props.record.kind)}
            icon={kindIcon(props.record.kind)}
          />
          <View class="flex-1" />
          <Button
            label="Edit"
            size="sm"
            icon="pencil"
            testID="memory-edit"
            onPress={() => controller.startEdit()}
          />
          <Button
            label="Delete"
            size="sm"
            icon="trash"
            variant="dangerOutline"
            testID="memory-delete"
            onPress={() => controller.askDelete()}
          />
        </View>
        <Text
          testID="memory-inspector-title"
          class="text-[15px] leading-[20px] font-semibold text-foreground"
        >
          {props.record.title}
        </Text>
        <If
          when={!controller.editing()}
          else={
            <View class="gap-2">
              <TextInput
                testID="memory-edit-body"
                value={controller.editBody()}
                onChange={(value) => controller.editBody.set(value)}
                multiline
                accessibilityLabel="Record body"
                class="min-h-[96px]"
              />
              <If when={controller.editError() != null}>
                <Text testID="memory-edit-error" class="text-[12px] text-destructive">
                  {controller.editError() ?? ""}
                </Text>
              </If>
              <View class="flex-row justify-end gap-2">
                <Button
                  label="Cancel"
                  size="sm"
                  testID="memory-edit-cancel"
                  onPress={() => controller.cancelEdit()}
                />
                <Button
                  label="Save"
                  size="sm"
                  variant="primary"
                  testID="memory-edit-save"
                  busy={controller.saving()}
                  onPress={() => void controller.saveEdit()}
                />
              </View>
            </View>
          }
        >
          <Text testID="memory-inspector-body" class="text-[13px] leading-[18px] text-foreground">
            {props.record.body}
          </Text>
        </If>
        <View class="gap-1.5">
          <If when={props.record.path != null && props.record.path !== ""}>
            <InspectorField label="Source" value={props.record.path ?? ""} mono />
          </If>
          <InspectorField
            label="Written by"
            value={writtenByLine(
              props.record.author,
              props.record.created_at,
              controller.nowMs(),
              controller.agents(),
            )}
            testID="memory-written-by"
          />
        </View>
        <View class="h-px bg-border" />
        <Text class="text-[11px] leading-[14px] font-semibold text-fg-3 uppercase">
          History
        </Text>
        <View testID="memory-history" class="gap-2.5">
          <Each
            of={[...props.record.history]}
            key={(item: RecordVersion) => item.id}
          >
            {(item, index) => (
              <HistoryRow
                version={item()}
                current={index() === 0}
                only={props.record.history.length === 1}
                nowMs={controller.nowMs()}
              />
            )}
          </Each>
        </View>
      </View>
    </Scroll>
  );
}

function HistoryRow(props: {
  readonly version: RecordVersion;
  readonly current: boolean;
  readonly only: boolean;
  readonly nowMs: number;
}) {
  const heading = () => {
    if (props.current && props.only) {
      return "Created";
    }
    if (props.current) {
      return "Current";
    }
    return "Superseded";
  };
  return (
    <View class="flex-row gap-2.5">
      <Icon
        name={props.current ? "pencil" : "history"}
        size={12}
        color={props.current ? "s-run" : "s-pause"}
        decorative
      />
      <View class="flex-1 min-w-0">
        <Text class="text-[12px] leading-[16px] text-foreground">
          <Text class="font-semibold">{heading()}</Text>
          {` · ${formatRelativeTime(props.version.created_at, props.nowMs)}`}
        </Text>
        <Text
          class={[
            "text-[12px] leading-[16px] text-muted-foreground",
            props.current ? "" : "line-through",
          ].join(" ")}
        >
          {props.version.body}
        </Text>
      </View>
    </View>
  );
}

function InspectorField(props: {
  readonly label: string;
  readonly value: string;
  readonly mono?: boolean;
  readonly testID?: string;
}) {
  return (
    <View class="flex-row gap-3">
      <Text class="w-[88px] flex-none text-[12px] leading-[16px] text-fg-3">
        {props.label}
      </Text>
      <Text
        testID={props.testID}
        class={[
          "flex-1 min-w-0 text-[12px] leading-[16px] text-foreground",
          props.mono === true ? "font-mono" : "",
        ].join(" ")}
      >
        {props.value}
      </Text>
    </View>
  );
}
