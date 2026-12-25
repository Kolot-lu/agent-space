import { Text, View } from "nsh";
import { Button as NshButton, Popover } from "nsh/base";
import { Button, Icon, StatusDot } from "../../ui";
import { createControlledOpen } from "../../ui/controlled-open";
import { ALL_DEVICES, statusText, summaryText, type DeviceEntry, type LinkState } from "./model";

export type DeviceSwitcherProps = {
  readonly entries: readonly DeviceEntry[];
  /** Selected device id or {@link ALL_DEVICES}. */
  readonly selected: string;
  readonly nowMs: number;
  readonly open?: boolean;
  readonly onOpenChange?: (open: boolean) => void;
  readonly onSelect: (id: string) => void;
  readonly onAddDevice?: () => void;
  /** `bar`: compact trigger with a popover (default). `sidebar`: full-width card, menu inline below. */
  readonly variant?: "bar" | "sidebar";
};

const DOT: Record<LinkState, string> = {
  online: "bg-s-done",
  connecting: "bg-s-wait",
  offline: "bg-s-idle",
  incompatible: "bg-s-fail",
  unauthorized: "bg-s-fail",
};

function selectedLabel(props: DeviceSwitcherProps): string {
  if (props.selected === ALL_DEVICES) {
    return "All devices";
  }
  return props.entries.find((e) => e.id === props.selected)?.name ?? "All devices";
}

/** Device switcher: "All devices", this machine and every remote device with its link state. */
export function DeviceSwitcher(props: DeviceSwitcherProps) {
  const { isOpen, setOpen } = createControlledOpen(props);
  const pick = (id: string): void => {
    setOpen(false);
    props.onSelect(id);
  };
  const menu = () => <DeviceMenu props={props} pick={pick} close={() => setOpen(false)} />;
  if (props.variant === "sidebar") {
    return (
      <View class="gap-1 flex-none">
        <NshButton
          testID="device-switcher"
          accessibilityLabel={`Device: ${selectedLabel(props)}`}
          expanded={isOpen()}
          onPress={() => setOpen(!isOpen())}
          class="flex-row items-center gap-2 px-2 py-1.5 rounded-(--radius) border border-line-2 bg-card hover:bg-surface-2 active:bg-surface-3"
        >
          <Icon name="server" size={14} color="fg-2" decorative />
          <View class="flex-1 min-w-0">
            <Text testID="device-switcher-label" class="text-[13px] font-medium text-foreground truncate">
              {selectedLabel(props)}
            </Text>
            <Text testID="device-switcher-summary" class="text-[11.5px] text-fg-3 truncate">
              {summaryText(props.entries)}
            </Text>
          </View>
          <Icon name={isOpen() ? "chev-down" : "chev-right"} size={12} color="fg-3" decorative />
        </NshButton>
        <If when={isOpen()}>
          <View class="rounded-(--radius-panel) border border-line-2 bg-card p-1 shadow-sm">
            {menu()}
          </View>
        </If>
      </View>
    );
  }
  return (
    <Popover
      open={isOpen()}
      onOpenChange={(event) => setOpen(event.open)}
      placement="bottom"
      align="start"
      offset={6}
      margin={8}
      popupClass="w-[280px] rounded-(--radius-panel) border border-border bg-popover p-1.5 shadow-sm"
      trigger={
        <NshButton
          testID="device-switcher"
          accessibilityLabel={`Device: ${selectedLabel(props)}`}
          hasPopup
          expanded={isOpen()}
          class="flex-row items-center gap-1.5 h-(--control-h-sm) px-2 rounded-(--radius-sm) border border-border hover:bg-surface-3 active:bg-surface-2"
        >
          <Icon name="cpu" size={14} color="fg-2" decorative />
          <Text testID="device-switcher-label" class="text-[13px] font-medium text-foreground">
            {selectedLabel(props)}
          </Text>
          <Icon name="chev-down" size={12} color="fg-2" decorative />
        </NshButton>
      }
    >
      {menu()}
    </Popover>
  );
}

function DeviceMenu(input: {
  readonly props: DeviceSwitcherProps;
  readonly pick: (id: string) => void;
  readonly close: () => void;
}) {
  const props = input.props;
  return (
    <View testID="device-switcher-menu" class="gap-0.5">
      <DeviceRow
        testID="device-option-all"
        label="All devices"
        hint={summaryText(props.entries)}
        selected={props.selected === ALL_DEVICES}
        onPress={() => input.pick(ALL_DEVICES)}
      />
      <Each of={props.entries} key={(e: DeviceEntry) => e.id}>
        {(entry) => (
          <DeviceRow
            testID={`device-option-${entry().id}`}
            label={entry().name}
            hint={statusText(entry(), props.nowMs)}
            state={entry().state}
            selected={props.selected === entry().id}
            onPress={() => input.pick(entry().id)}
          />
        )}
      </Each>
      <If when={props.onAddDevice != null}>
        <View class="h-px bg-border mx-0.5 my-1" />
        <Button
          testID="device-option-add"
          icon="plus"
          label="Add device…"
          variant="ghost"
          size="sm"
          class="w-full justify-start"
          onPress={() => {
            input.close();
            props.onAddDevice?.();
          }}
        />
      </If>
    </View>
  );
}

function DeviceRow(props: {
  readonly testID: string;
  readonly label: string;
  readonly hint: string;
  readonly state?: LinkState;
  readonly selected: boolean;
  readonly onPress: () => void;
}) {
  return (
    <NshButton
      testID={props.testID}
      selected={props.selected}
      onPress={props.onPress}
      class="flex-row items-center gap-2 px-2 py-1.5 rounded-(--radius) hover:bg-surface-2 active:bg-surface-3 selected:bg-surface-3"
    >
      <If when={props.state != null}>
        <StatusDot toneClass={DOT[props.state ?? "online"]} accessibilityLabel={props.state ?? ""} />
      </If>
      <If when={props.state == null}>
        <Icon name="grid" size={12} color="fg-2" decorative />
      </If>
      <Text class="shrink-0 max-w-[60%] text-[13px] text-foreground truncate">{props.label}</Text>
      <Text class="flex-1 min-w-0 text-right text-[11px] text-fg-3 truncate">{props.hint}</Text>
    </NshButton>
  );
}
