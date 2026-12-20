import { Text, View } from "nsh";
import { Badge, Button, Panel } from "../../ui";
import { ClassBadge } from "./class-badge";
import { ConfirmBanner } from "./confirm-banner";
import type { StorageController } from "./controller";
import { formatStorageSize } from "./format";

export type AsksSectionProps = {
  readonly controller: StorageController;
};

/**
 * Kept items an agent asked the user to remove.
 */
export function AsksSection(props: AsksSectionProps) {
  const asks = () => props.controller.asks();
  return (
    <If when={asks().length > 0}>
      <View testID="storage-asks" class="gap-2">
        <View class="flex-row items-baseline gap-2">
          <Text class="text-[15px] font-semibold text-foreground">
            Needs your decision
          </Text>
          <Badge status="waiting" label={String(asks().length)} testID="storage-asks-count" />
          <Text class="text-[12px] text-fg-3">
            Agents can’t remove kept items. They asked you.
          </Text>
        </View>
        <Panel class="overflow-hidden">
          <Each of={asks()} key={(item) => item.id}>
            {(item) => <AskRow item={item()} controller={props.controller} />}
          </Each>
        </Panel>
      </View>
    </If>
  );
}

function AskRow(props: {
  readonly item: ReturnType<StorageController["asks"]>[number];
  readonly controller: StorageController;
}) {
  const item = () => props.item;
  const agent = () =>
    props.controller.agentName(item().approval_requested_by);
  const confirming = () => {
    const current = props.controller.confirm();
    return current != null && current.itemId === item().id;
  };
  return (
    <View
      testID={`storage-ask-${item().id}`}
      class="px-3 py-2.5 border-t border-border gap-2"
    >
      <View class="flex-row items-center gap-2.5 flex-wrap">
        <View class="w-6 h-6 rounded-full bg-accent items-center justify-center">
          <Text class="text-[11px] font-semibold text-accent-foreground">
            {agent().slice(0, 1).toUpperCase()}
          </Text>
        </View>
        <View class="flex-1 min-w-[240px]">
          <Text class="text-[13px] text-foreground">
            <Text class="font-semibold">{agent()}</Text>
            {" asks to remove"}
          </Text>
          <Text class="font-mono text-[12px] text-muted-foreground">
            {item().rel_path}
          </Text>
        </View>
        <Text class="text-[13px] font-semibold text-foreground tabular-nums">
          {formatStorageSize(item().bytes)}
        </Text>
        <ClassBadge value={item().class} nowMs={props.controller.nowMs()} />
        <Button
          label="Remove…"
          size="sm"
          testID={`storage-ask-remove-${item().id}`}
          onPress={() => props.controller.requestRemove(item(), true)}
        />
        <Button
          label="Dismiss"
          size="sm"
          variant="ghost"
          testID={`storage-ask-dismiss-${item().id}`}
          onPress={() => props.controller.dismissAsk(item().id)}
        />
      </View>
      <If when={confirming()}>
        <ConfirmBanner
          item={item()}
          controller={props.controller}
          typed={props.controller.confirm()?.kind === "typed"}
        />
      </If>
    </View>
  );
}
