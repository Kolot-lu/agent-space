import { Text } from "nsh";
import { Banner, Button } from "../../ui";
import type { SyncNote } from "./device-session";
import type { DeviceEntry } from "./model";

function clock(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** "<device> offline since 14:02 · agents there keep working", one strip per offline device. */
export function OfflineBanners(props: {
  readonly devices: readonly DeviceEntry[];
  readonly onReconnect?: (id: string) => void;
}) {
  return (
    <Each of={props.devices} key={(d: DeviceEntry) => d.id}>
      {(device) => (
        <Banner
          tone="warn"
          icon="moon"
          testID={`device-offline-${device().id}`}
          actions={
            <Button
              label="Reconnect"
              size="sm"
              testID={`device-offline-reconnect-${device().id}`}
              onPress={() => props.onReconnect?.(device().id)}
            />
          }
        >
          <Text class="text-[13px] text-foreground">
            {`${device().name} offline${
              device().offlineSince == null ? "" : ` since ${clock(device().offlineSince!)}`
            } · agents there keep working`}
          </Text>
        </Banner>
      )}
    </Each>
  );
}

/** "Synced 128 events · 2 items need you" after a link came back. */
export function SyncedNotes(props: {
  readonly notes: readonly SyncNote[];
  readonly onDismiss: (device: string) => void;
}) {
  return (
    <Each of={props.notes} key={(n: SyncNote) => n.device}>
      {(note) => (
        <Banner
          tone="success"
          testID={`device-synced-${note().device}`}
          actions={
            <Button
              label="Dismiss"
              size="sm"
              variant="ghost"
              testID={`device-synced-dismiss-${note().device}`}
              onPress={() => props.onDismiss(note().device)}
            />
          }
        >
          <Text class="text-[13px] text-foreground">
            {`${note().deviceName} reconnected · Synced ${note().events} events · ${note().needsYou} items need you`}
          </Text>
        </Banner>
      )}
    </Each>
  );
}

/** "Update available on <device>" for remote daemons that run another version. */
export function UpdateAvailableNotes(props: { readonly devices: readonly DeviceEntry[] }) {
  return (
    <Each of={props.devices} key={(d: DeviceEntry) => d.id}>
      {(device) => (
        <Banner tone="info" testID={`device-update-${device().id}`}>
          <Text class="text-[13px] text-foreground">{`Update available on ${device().name}`}</Text>
        </Banner>
      )}
    </Each>
  );
}
