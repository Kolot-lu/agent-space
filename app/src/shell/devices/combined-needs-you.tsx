import { Scroll, Text, View } from "nsh";
import { Button, Chip, EmptyState, Panel } from "../../ui";
import type { NeedsYouItem } from "./needs-you";

/**
 * "Needs you" across all devices: questions and permission requests, each with
 * its device and project. Opening an item routes to that device's project.
 */
export function CombinedNeedsYou(props: {
  readonly items: readonly NeedsYouItem[];
  readonly onOpen: (item: NeedsYouItem) => void;
  readonly testID?: string;
}) {
  return (
    <View testID={props.testID ?? "combined-needs-you"} class="gap-2">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        {`Needs you · ${props.items.length}`}
      </Text>
      <If when={props.items.length === 0}>
        <EmptyState
          testID="combined-needs-you-empty"
          title="All clear"
          description="Nothing is waiting for you on any device."
          class="py-4"
        />
      </If>
      <If when={props.items.length > 0}>
        <Scroll class="max-h-[360px]" contentClass="gap-2">
          <Each of={props.items} key={(i: NeedsYouItem) => i.key}>
            {(item) => (
              <Panel testID={`needs-you-all-${item().key}`} class="p-2.5 gap-1.5">
                <View class="flex-row items-center gap-1.5 flex-wrap">
                  <Chip label={item().deviceName} icon="cpu" testID={`needs-you-device-${item().key}`} />
                  <Text class="text-[12px] text-muted-foreground">{item().projectName}</Text>
                  <Chip label={item().kind === "permission" ? "Permission" : "Question"} />
                </View>
                <Text class="text-[13px] text-foreground" style={{ numberOfLines: 2 }}>
                  {item().text}
                </Text>
                <Button
                  label="Open"
                  size="sm"
                  variant="ghost"
                  class="self-start"
                  testID={`needs-you-all-open-${item().key}`}
                  onPress={() => props.onOpen(item())}
                />
              </Panel>
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
