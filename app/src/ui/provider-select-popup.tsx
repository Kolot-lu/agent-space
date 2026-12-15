import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { ProviderInfo } from "../generated";
import { Icon } from "./icons";
import { ProviderLogo } from "./provider-logo";

/** Design max height for the open list (ProviderSelect.dc.html). */
export const PROVIDER_SELECT_MAX_HEIGHT = 360;

/**
 * Height of the scroll viewport: content height, capped at the design max.
 */
export function estimateProviderListHeight(
  availableCount: number,
  plannedCount: number,
): number {
  const availableHeader = 22;
  const availableRow = 30;
  const plannedHeader = 22;
  const plannedRow = 28;
  const divider = 10;
  const pad = 8;
  let height = pad + availableHeader + availableCount * availableRow;
  if (plannedCount > 0) {
    height += divider + plannedHeader + plannedCount * plannedRow;
  }
  return Math.min(PROVIDER_SELECT_MAX_HEIGHT, Math.max(height, availableRow));
}

export type ProviderSelectTriggerProps = {
  readonly testID: string;
  readonly label: string;
  readonly name: string;
  readonly provider: string;
  readonly planned: boolean;
  readonly notSetUp: boolean;
  readonly disabled: boolean;
  readonly expanded: boolean;
};

/**
 * Closed select face: logo, name, optional chips, chevron.
 */
export function ProviderSelectTrigger(props: ProviderSelectTriggerProps) {
  const hint = props.notSetUp ? ", not set up" : props.planned ? ", coming soon" : "";
  return (
    <View
      testID={props.testID}
      accessibilityLabel={`${props.label}: ${props.name}${hint}`}
      class={[
        "h-(--control-h) w-full flex-row items-center gap-2 px-2.5 rounded-(--radius) border border-input bg-card",
        props.disabled ? "opacity-50" : "hover:bg-surface-2",
        props.planned ? "opacity-80" : "",
      ].join(" ")}
    >
      <ProviderLogo
        provider={props.provider}
        size={16}
        displayName={props.name}
        testID={`${props.testID}-logo-${props.provider}`}
      />
      <Text class="flex-1 min-w-0 text-[13px] text-foreground truncate">{props.name}</Text>
      <If when={props.notSetUp}>
        <NotSetUpChip testID={`${props.testID}-not-set-up`} />
      </If>
      <If when={props.planned}>
        <SoonChip />
      </If>
      <Icon name="chev-down" size={12} color="fg-3" decorative />
    </View>
  );
}

export type ProviderSelectPopupListProps = {
  readonly testID: string;
  readonly label: string;
  readonly value: string;
  readonly available: readonly ProviderInfo[];
  readonly planned: readonly ProviderInfo[];
  readonly highlight: number;
  readonly isReady?: (provider: string) => boolean;
  readonly onHighlight: (index: number) => void;
  readonly onPick: (id: string) => void;
  readonly onKey: (key: string) => void;
};

/**
 * Open list: Available rows, then disabled Coming soon.
 */
export function ProviderSelectPopupList(props: ProviderSelectPopupListProps) {
  return (
    <View
      focusable
      captureKeys={["ArrowDown", "ArrowUp", "Enter", "Home", "End"]}
      accessibilityLabel={props.label}
      class="gap-0.5"
      onKeyDown={(event) => props.onKey(event.key)}
    >
      <Text class="px-2 pt-1.5 pb-0.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3">
        Available
      </Text>
      <Each of={props.available}>
        {(provider, index) => {
          const row = provider();
          return (
            <AvailableRow
              testID={props.testID}
              provider={row}
              selected={row.id === props.value}
              highlighted={index() === props.highlight}
              ready={props.isReady == null ? true : props.isReady(row.id)}
              onPick={props.onPick}
              onHighlight={() => props.onHighlight(index())}
            />
          );
        }}
      </Each>
      <If when={props.planned.length > 0}>
        <PlannedSection testID={props.testID} planned={props.planned} />
      </If>
    </View>
  );
}

function AvailableRow(props: {
  readonly testID: string;
  readonly provider: ProviderInfo;
  readonly selected: boolean;
  readonly highlighted: boolean;
  readonly ready: boolean;
  readonly onPick: (id: string) => void;
  readonly onHighlight: () => void;
}) {
  const row = props.provider;
  return (
    <NshButton
      testID={`${props.testID}-option-${row.id}`}
      selected={props.selected}
      accessibilityLabel={row.display_name}
      class={[
        "h-[30px] w-full flex-row items-center gap-2 px-2 rounded-(--radius-sm)",
        props.selected ? "bg-accent-soft" : "",
        props.highlighted ? "bg-surface-2" : "",
        "hover:bg-surface-2",
      ].join(" ")}
      onPress={() => props.onPick(row.id)}
      onMouseEnter={props.onHighlight}
    >
      <ProviderLogo provider={row.id} size={16} displayName={row.display_name} />
      <Text class="flex-1 min-w-0 text-[13px] text-popover-foreground truncate">
        {row.display_name}
      </Text>
      <Text class={`text-[12px] ${props.ready ? "text-fg-3" : "text-s-wait"}`}>
        {props.ready ? "Ready" : "Not set up"}
      </Text>
      <If when={props.selected}>
        <Icon name="check-circle" size={12} color="accent" decorative />
      </If>
    </NshButton>
  );
}

function PlannedSection(props: {
  readonly testID: string;
  readonly planned: readonly ProviderInfo[];
}) {
  return (
    <View class="gap-0.5">
      <View class="h-px bg-border mx-1.5 my-1" />
      <Text
        testID={`${props.testID}-coming-soon`}
        class="px-2 pt-1 pb-0.5 text-[11px] font-semibold uppercase tracking-wider text-fg-3"
      >
        Coming soon
      </Text>
      <Each of={props.planned}>
        {(provider) => {
          const row = provider();
          return (
            <NshButton
              testID={`${props.testID}-option-${row.id}`}
              accessibilityLabel={`${row.display_name}, coming soon`}
              class="h-[28px] w-full flex-row items-center gap-2 px-2 opacity-75"
              onPress={() => undefined}
            >
              <ProviderLogo provider={row.id} size={16} displayName={row.display_name} />
              <Text class="flex-1 min-w-0 text-[13px] text-fg-3 truncate">{row.display_name}</Text>
              <SoonChip />
            </NshButton>
          );
        }}
      </Each>
    </View>
  );
}

function NotSetUpChip(props: { readonly testID?: string }) {
  return (
    <View
      testID={props.testID}
      class="h-[18px] flex-row items-center gap-1 px-1.5 rounded-[5px] bg-s-wait-bg"
    >
      <Icon name="hourglass" size={12} color="s-wait" decorative />
      <Text class="text-[10.5px] text-s-wait">Not set up</Text>
    </View>
  );
}

function SoonChip() {
  return (
    <View class="h-[17px] px-1.5 rounded-[5px] border-[0.5px] border-border bg-surface-2">
      <Text class="text-[10.5px] leading-[16px] text-fg-2">Coming soon</Text>
    </View>
  );
}
