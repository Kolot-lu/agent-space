import { signal } from "nsh";
import { AppDialog, Button } from "../../ui";
import { CombinedNeedsYou } from "./combined-needs-you";
import type { DeviceSession } from "./device-session";
import { DeviceSwitcher } from "./device-switcher";
import type { NeedsYouItem } from "./needs-you";

/** Combined "needs you" list of every device, for the Devices screen. */
export function DevicesNeedsYou(props: {
  readonly devices: DeviceSession;
  readonly onOpen: (item: NeedsYouItem) => void;
}) {
  return <CombinedNeedsYou items={props.devices.needsYou()} onOpen={props.onOpen} />;
}

/** Switcher plus the "Needs you" entry (device harnesses; the app puts the switcher in the sidebar). */
export function DeviceBar(props: {
  readonly devices: DeviceSession;
  readonly nowMs?: number;
  readonly onOpenItem: (item: NeedsYouItem) => void;
  readonly onAddDevice: () => void;
}) {
  const devices = props.devices;
  return (
    <>
      <DeviceSwitcher
        entries={devices.registry.entries()}
        selected={devices.filter()}
        nowMs={props.nowMs ?? Date.now()}
        onSelect={devices.select}
        onAddDevice={props.onAddDevice}
      />
      <DeviceNeedsYouButton devices={devices} onOpenItem={props.onOpenItem} />
    </>
  );
}

/** "Needs you · N" across every device, with the combined list in a dialog. */
export function DeviceNeedsYouButton(props: {
  readonly devices: DeviceSession;
  readonly onOpenItem: (item: NeedsYouItem) => void;
}) {
  const open = signal(false);
  const devices = props.devices;
  const count = (): number => devices.needsYou().length;
  return (
    <>
      <If when={count() > 0}>
        <Button
          label={`Needs you · ${count()}`}
          size="sm"
          icon="shield"
          testID="device-needs-you"
          onPress={() => open.set(true)}
        />
      </If>
      <AppDialog
        open={open()}
        animation="fade"
        accessibilityLabel="Needs you"
        onOpenChange={({ open: next }) => open.set(next)}
        class="m-auto w-[560px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm p-4"
      >
        <DevicesNeedsYou
          devices={devices}
          onOpen={(item) => {
            open.set(false);
            props.onOpenItem(item);
          }}
        />
      </AppDialog>
    </>
  );
}
