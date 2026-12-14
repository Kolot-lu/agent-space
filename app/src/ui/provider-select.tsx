import { Text, View, signal } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import { visibleProviders } from "../dev-mode";
import type { ProviderInfo } from "../generated";
import { Icon } from "./icons";
import {
  ProviderLogo,
  availableProviders,
  displayNameOf,
  isPlannedProvider,
  plannedProviders,
} from "./provider-logo";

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
  readonly testID?: string;
};

/**
 * Custom provider picker: logo + display name, Available then Coming soon.
 */
export function ProviderSelect(props: ProviderSelectProps) {
  const localOpen = signal(false);
  const highlight = signal(0);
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
  const notSetUp = () => {
    if (plannedValue()) {
      return false;
    }
    if (props.isReady == null) {
      return false;
    }
    return !props.isReady(props.value);
  };

  function pick(id: string): void {
    props.onChange(id);
    setOpen(false);
  }

  function onPopupKey(key: string): void {
    const ids = available().map((provider) => provider.id);
    if (ids.length === 0) {
      return;
    }
    let index = highlight();
    if (key === "ArrowDown") {
      index = Math.min(ids.length - 1, index + 1);
    } else if (key === "ArrowUp") {
      index = Math.max(0, index - 1);
    } else if (key === "Home") {
      index = 0;
    } else if (key === "End") {
      index = ids.length - 1;
    } else if (key === "Enter") {
      const id = ids[index];
      if (id != null) {
        pick(id);
      }
      return;
    } else {
      return;
    }
    highlight.set(index);
  }

  return (
    <View class="flex-1 min-w-0 gap-1">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      <View class="flex-row items-center gap-2">
        <View class="flex-1 min-w-0">
          <Popover
            open={isOpen()}
            onOpenChange={(event) => {
              if (props.disabled === true) {
                return;
              }
              setOpen(event.open);
            }}
            placement="bottom"
            align="start"
            offset={4}
            popupClass="min-w-[260px] max-h-[360px] rounded-(--radius) border border-border bg-popover p-1 shadow-sm transition-opacity duration-150 ease-out"
            popupStartingClass="opacity-0"
            popupEndingClass="opacity-0"
            trigger={
              <Trigger
                testID={testID()}
                label={props.label}
                name={name()}
                provider={props.value}
                planned={plannedValue()}
                notSetUp={notSetUp()}
                disabled={props.disabled === true}
                expanded={isOpen()}
              />
            }
          >
            <If when={isOpen()}>
              <PopupList
                testID={testID()}
                label={props.label}
                value={props.value}
                available={available()}
                planned={planned()}
                highlight={highlight()}
                isReady={props.isReady}
                onHighlight={(index) => highlight.set(index)}
                onPick={pick}
                onKey={onPopupKey}
              />
            </If>
          </Popover>
        </View>
        <If when={notSetUp()}>
          <NshButton
            testID={`${testID()}-setup`}
            accessibilityLabel={`Set up ${name()}`}
            class="h-(--control-h-sm) px-1 rounded-(--radius-sm) hover:bg-surface-2"
            onPress={() => props.onSetup?.(props.value)}
          >
            <Text class="text-[13px] text-accent">Set up</Text>
          </NshButton>
        </If>
      </View>
    </View>
  );
}

function Trigger(props: {
  readonly testID: string;
  readonly label: string;
  readonly name: string;
  readonly provider: string;
  readonly planned: boolean;
  readonly notSetUp: boolean;
  readonly disabled: boolean;
  readonly expanded: boolean;
}) {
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
      <ProviderLogo provider={props.provider} size={16} displayName={props.name} />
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

function PopupList(props: {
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
}) {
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
          const selected = row.id === props.value;
          const ready = props.isReady == null ? true : props.isReady(row.id);
          return (
            <NshButton
              testID={`${props.testID}-option-${row.id}`}
              selected={selected}
              accessibilityLabel={row.display_name}
              class={[
                "h-[30px] w-full flex-row items-center gap-2 px-2 rounded-(--radius-sm)",
                selected ? "bg-accent-soft" : "",
                index() === props.highlight ? "bg-surface-2" : "",
                "hover:bg-surface-2",
              ].join(" ")}
              onPress={() => props.onPick(row.id)}
              onMouseEnter={() => props.onHighlight(index())}
            >
              <ProviderLogo provider={row.id} size={16} displayName={row.display_name} />
              <Text class="flex-1 min-w-0 text-[13px] text-popover-foreground truncate">
                {row.display_name}
              </Text>
              <Text class={`text-[12px] ${ready ? "text-fg-3" : "text-s-wait"}`}>
                {ready ? "Ready" : "Not set up"}
              </Text>
              <If when={selected}>
                <Icon name="check-circle" size={12} color="accent" decorative />
              </If>
            </NshButton>
          );
        }}
      </Each>
      <If when={props.planned.length > 0}>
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
      </If>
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
