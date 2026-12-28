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

/** The switcher above a screen (device harnesses; the app puts it in the sidebar). */
export function DeviceBar(props: {
  readonly devices: DeviceSession;
  readonly nowMs?: number;
  readonly onAddDevice: () => void;
}) {
  const devices = props.devices;
  return (
    <DeviceSwitcher
      entries={devices.registry.entries()}
      selected={devices.filter()}
      nowMs={props.nowMs ?? Date.now()}
      onSelect={devices.select}
      onAddDevice={props.onAddDevice}
    />
  );
}
