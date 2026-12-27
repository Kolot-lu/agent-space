import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { ProviderLogo } from "./provider-logo";
import { AgentStateIcon } from "./agent-state-icon";
import type { StatusKind } from "./tokens";

export type AgentNavItemProps = {
  /** Mono display name. */
  readonly name: string;
  /** Human status word (also used in accessibility). */
  readonly statusLabel: string;
  /** State shown by the icon before the name. */
  readonly statusKind: StatusKind;
  /** Sentence shown when the icon is hovered. */
  readonly statusTooltip: string;
  /**
   * Right-side hint: unread count when &gt; 0, else optional limit-waiting
   * slot (time string when the protocol provides it).
   */
  readonly unreadCount?: number;
  /** Typed slot for limit-waiting resume time; shown when unread is 0. */
  readonly limitHint?: string | null;
  /** Faint shortcut label (⌘1…) shown on hover/focus for the first 9 rows. */
  readonly shortcutHint?: string | null;
  readonly providerId?: string;
  readonly providerDisplayName?: string;
  readonly selected?: boolean;
  readonly onPress?: () => void;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Sidebar agent row: state icon (never colour alone) + mono name + hint.
 */
export function AgentNavItem(props: AgentNavItemProps) {
  const unreadCount = () => props.unreadCount ?? 0;
  const limitHint = () => props.limitHint ?? null;
  const rightHint = (): string | null => {
    const unread = unreadCount();
    if (unread > 0) {
      return String(unread);
    }
    const limit = limitHint();
    if (limit != null && limit !== "") {
      return limit;
    }
    return null;
  };
  const label = () => {
    const unread = unreadCount();
    return unread > 0
      ? `${props.name}, ${props.statusLabel}, ${unread} unread`
      : `${props.name}, ${props.statusLabel}`;
  };
  const rowClass = () =>
    [
      "group flex-row items-center gap-2 h-[26px] px-2 rounded-(--radius)",
      props.selected ? "bg-accent-soft" : "",
      props.class ?? "",
    ].join(" ");
  const body = (
    <>
      <AgentStateIcon
        kind={props.statusKind}
        tooltip={props.statusTooltip}
        testID={props.testID != null ? `${props.testID}-state` : undefined}
      />
      <Text class="flex-1 min-w-0 font-mono text-[12px] leading-[16px] text-foreground truncate">
        {props.name}
      </Text>
      <If when={rightHint() != null}>
        <Text
          testID={props.testID != null ? `${props.testID}-unread` : undefined}
          class={[
            "text-[11px] leading-[14px] flex-none min-w-[14px] text-center",
            unreadCount() > 0
              ? "font-semibold text-accent"
              : "text-muted-foreground tabular-nums",
          ].join(" ")}
        >
          {rightHint()!}
        </Text>
      </If>
      <If
        when={
          props.shortcutHint != null &&
          props.shortcutHint !== "" &&
          rightHint() == null
        }
      >
        <Text class="text-[11px] leading-[14px] text-fg-3 flex-none opacity-0 group-hover:opacity-100 group-focus:opacity-100">
          {props.shortcutHint}
        </Text>
      </If>
      {/* Last, so it stands in one column whatever comes before it. */}
      <If when={props.providerId != null && props.providerDisplayName != null}>
        <ProviderLogo
          provider={props.providerId ?? ""}
          size={16}
          testID={props.testID != null ? `${props.testID}-provider` : undefined}
          displayName={props.providerDisplayName ?? ""}
        />
      </If>
    </>
  );
  if (props.onPress == null) {
    return (
      <View testID={props.testID} accessibilityLabel={label()} class={rowClass()}>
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
      class={`${rowClass()} hover:bg-surface-2 active:bg-surface-3 selected:bg-accent-soft`}
    >
      {body}
    </NshButton>
  );
}
