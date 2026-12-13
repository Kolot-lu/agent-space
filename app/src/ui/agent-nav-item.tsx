import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";

export type AgentNavItemProps = {
  /** Mono display name. */
  readonly name: string;
  /** Human status word (also used in accessibility). */
  readonly statusLabel: string;
  /** Right-side hint (status word or short detail). */
  readonly hint: string;
  /** Theme color class for the status dot (e.g. `bg-s-run`). */
  readonly dotClass: string;
  /** Unread mailbox count for this agent (hidden when 0). */
  readonly unreadCount?: number;
  readonly selected?: boolean;
  readonly onPress?: () => void;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Sidebar agent row: status dot (never colour alone) + mono name + hint.
 */
export function AgentNavItem(props: AgentNavItemProps) {
  const unreadCount = () => props.unreadCount ?? 0;
  const label = () => {
    const unread = unreadCount();
    return unread > 0
      ? `${props.name}, ${props.statusLabel}, ${unread} unread`
      : `${props.name}, ${props.statusLabel}`;
  };
  const rowClass = [
    "flex-row items-center gap-2 h-[26px] px-2 rounded-(--radius)",
    props.selected ? "bg-accent-soft" : "",
    props.class ?? "",
  ].join(" ");
  const body = (
    <>
      <View
        accessibilityLabel={props.statusLabel}
        class={[
          "w-2 h-2 rounded-full flex-none mx-0.5",
          props.dotClass,
        ].join(" ")}
      />
      <Text class="flex-1 min-w-0 font-mono text-[12px] leading-[16px] text-foreground truncate">
        {props.name}
      </Text>
      <If when={unreadCount() > 0}>
        <Text
          testID={props.testID != null ? `${props.testID}-unread` : undefined}
          class="text-[11px] leading-[14px] font-semibold text-accent flex-none min-w-[14px] text-center"
        >
          {String(unreadCount())}
        </Text>
      </If>
      <Text class="text-[12px] leading-[16px] text-muted-foreground flex-none">
        {props.hint}
      </Text>
    </>
  );
  if (props.onPress == null) {
    return (
      <View testID={props.testID} accessibilityLabel={label()} class={rowClass}>
        {body}
      </View>
    );
  }
  return (
    <NshButton
      onPress={props.onPress}
      selected={props.selected}
      testID={props.testID}
      accessibilityLabel={label()}
      class={`${rowClass} hover:bg-surface-2 active:bg-surface-3 selected:bg-accent-soft`}
    >
      {body}
    </NshButton>
  );
}
