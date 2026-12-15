import { Scroll, Text, View, signal } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import { visibleProviders } from "../dev-mode";
import type { ProviderInfo } from "../generated";
import {
  PROVIDER_SELECT_MAX_HEIGHT,
  ProviderSelectPopupList,
  ProviderSelectTrigger,
  estimateProviderListHeight,
} from "./provider-select-popup";
import {
  availableProviders,
  displayNameOf,
  isPlannedProvider,
  plannedProviders,
} from "./provider-logo";

export {
  PROVIDER_SELECT_MAX_HEIGHT,
  estimateProviderListHeight,
} from "./provider-select-popup";

export type ProviderSelectProps = {
  readonly value: string;
  readonly providers: readonly ProviderInfo[];
  /** When false for the current available provider, shows Not set up. */
  readonly isReady?: (provider: string) => boolean;
  readonly onChange: (provider: string) => void;
  readonly onSetup?: (provider: string) => void;
  readonly label: string;
  readonly disabled?: boolean;
  readonly open?: boolean;
  readonly onOpenChange?: (open: boolean) => void;
  /** Initial scroll offset of the open list (screenshots / tests). */
  readonly listOffsetY?: number;
  readonly testID?: string;
};

/**
 * Custom provider picker: logo + display name, Available then Coming soon.
 * List grows up to {@link PROVIDER_SELECT_MAX_HEIGHT} and scrolls inside.
 */
export function ProviderSelect(props: ProviderSelectProps) {
  const localOpen = signal(false);
  const highlight = signal(0);
  const roomCap = signal(PROVIDER_SELECT_MAX_HEIGHT);
  const isOpen = () => props.open ?? localOpen();
  const setOpen = (next: boolean): void => {
    if (props.open === undefined) {
      localOpen.set(next);
    }
    props.onOpenChange?.(next);
  };
  const testID = () => props.testID ?? "provider-select";
  const catalog = () => visibleProviders(props.providers);
  const available = () => availableProviders(catalog());
  const planned = () => plannedProviders(catalog());
  const name = () => displayNameOf(props.value, catalog());
  const plannedValue = () => isPlannedProvider(props.value, props.providers);
  const notSetUp = () => isNotSetUp(props, plannedValue());
  return (
    <View class="flex-1 min-w-0 gap-1">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      <View class="flex-row items-center gap-2">
        <View class="flex-1 min-w-0">
          <ProviderSelectPopover
            props={props}
            testID={testID()}
            isOpen={isOpen()}
            setOpen={setOpen}
            roomCap={roomCap}
            highlight={highlight}
            available={available()}
            planned={planned()}
            name={name()}
            plannedValue={plannedValue()}
            notSetUp={notSetUp()}
          />
        </View>
        <If when={notSetUp()}>
          <SetupLink
            testID={testID()}
            name={name()}
            provider={props.value}
            onSetup={props.onSetup}
          />
        </If>
      </View>
    </View>
  );
}

function isNotSetUp(props: ProviderSelectProps, planned: boolean): boolean {
  if (planned || props.isReady == null) {
    return false;
  }
  return !props.isReady(props.value);
}

function SetupLink(props: {
  readonly testID: string;
  readonly name: string;
  readonly provider: string;
  readonly onSetup?: (provider: string) => void;
}) {
  return (
    <NshButton
      testID={`${props.testID}-setup`}
      accessibilityLabel={`Set up ${props.name}`}
      class="h-(--control-h-sm) px-1 rounded-(--radius-sm) hover:bg-surface-2"
      onPress={() => props.onSetup?.(props.provider)}
    >
      <Text class="text-[13px] text-accent">Set up</Text>
    </NshButton>
  );
}

type CapSignal = { (): number; set: (value: number) => void };
type HighlightSignal = { (): number; set: (value: number) => void };

type ProviderSelectPopoverProps = {
  readonly props: ProviderSelectProps;
  readonly testID: string;
  readonly isOpen: boolean;
  readonly setOpen: (open: boolean) => void;
  readonly roomCap: CapSignal;
  readonly highlight: HighlightSignal;
  readonly available: readonly ProviderInfo[];
  readonly planned: readonly ProviderInfo[];
  readonly name: string;
  readonly plannedValue: boolean;
  readonly notSetUp: boolean;
};

function ProviderSelectPopover(props: ProviderSelectPopoverProps) {
  const outer = props.props;
  const pick = (id: string): void => {
    outer.onChange(id);
    props.setOpen(false);
  };
  return (
    <Popover
      open={props.isOpen}
      onOpenChange={(event) => {
        if (outer.disabled !== true) {
          props.setOpen(event.open);
        }
      }}
      onPosition={({ available: room }) => applyRoomCap(props.roomCap, room.height)}
      placement="bottom"
      align="start"
      offset={4}
      margin={8}
      popupClass="min-w-[260px] rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out"
      popupStyle={{ maxHeight: PROVIDER_SELECT_MAX_HEIGHT }}
      popupStartingClass="opacity-0"
      popupEndingClass="opacity-0"
      trigger={popoverTrigger(props, outer)}
    >
      <If when={props.isOpen}>
        <OpenProviderList
          testID={props.testID}
          outer={outer}
          available={props.available}
          planned={props.planned}
          roomCap={props.roomCap()}
          highlight={props.highlight}
          onPick={pick}
        />
      </If>
    </Popover>
  );
}

function popoverTrigger(
  props: ProviderSelectPopoverProps,
  outer: ProviderSelectProps,
) {
  return (
    <ProviderSelectTrigger
      testID={props.testID}
      label={outer.label}
      name={props.name}
      provider={outer.value}
      planned={props.plannedValue}
      notSetUp={props.notSetUp}
      disabled={outer.disabled === true}
      expanded={props.isOpen}
    />
  );
}

function OpenProviderList(props: {
  readonly testID: string;
  readonly outer: ProviderSelectProps;
  readonly available: readonly ProviderInfo[];
  readonly planned: readonly ProviderInfo[];
  readonly roomCap: number;
  readonly highlight: HighlightSignal;
  readonly onPick: (id: string) => void;
}) {
  const listOffset =
    props.outer.listOffsetY != null && props.outer.listOffsetY > 0
      ? { y: props.outer.listOffsetY }
      : undefined;
  const listHeight = Math.min(
    estimateProviderListHeight(props.available.length, props.planned.length),
    props.roomCap,
  );
  return (
    <Scroll
      testID={`${props.testID}-list-scroll`}
      style={{ height: listHeight }}
      class="w-full"
      contentOffset={listOffset}
    >
      <ProviderSelectPopupList
        testID={props.testID}
        label={props.outer.label}
        value={props.outer.value}
        available={props.available}
        planned={props.planned}
        highlight={props.highlight()}
        isReady={props.outer.isReady}
        onHighlight={(index) => props.highlight.set(index)}
        onPick={props.onPick}
        onKey={(key) =>
          handlePopupKey(key, props.available, props.highlight, props.onPick)
        }
      />
    </Scroll>
  );
}

function applyRoomCap(roomCap: CapSignal, roomHeight: number): void {
  const next = Math.min(
    PROVIDER_SELECT_MAX_HEIGHT,
    Math.max(80, Math.floor(roomHeight) - 8),
  );
  if (next !== roomCap()) {
    roomCap.set(next);
  }
}

function handlePopupKey(
  key: string,
  available: readonly ProviderInfo[],
  highlight: HighlightSignal,
  pick: (id: string) => void,
): void {
  const ids = available.map((provider) => provider.id);
  if (ids.length === 0) {
    return;
  }
  const next = nextHighlightIndex(key, highlight(), ids.length);
  if (next == null) {
    return;
  }
  if (typeof next === "string") {
    const id = ids[highlight()];
    if (id != null) {
      pick(id);
    }
    return;
  }
  highlight.set(next);
}

function nextHighlightIndex(
  key: string,
  current: number,
  length: number,
): number | "enter" | null {
  if (key === "ArrowDown") {
    return Math.min(length - 1, current + 1);
  }
  if (key === "ArrowUp") {
    return Math.max(0, current - 1);
  }
  if (key === "Home") {
    return 0;
  }
  if (key === "End") {
    return length - 1;
  }
  if (key === "Enter") {
    return "enter";
  }
  return null;
}
