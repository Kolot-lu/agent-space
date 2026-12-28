import { Text } from "nsh";
import { Banner, Button } from "../../ui";
import type { SyncNote } from "./device-session";
import type { LinkNotice } from "./link-notices";
import type { DeviceEntry } from "./model";

/** One strip per device that cannot be asked right now, with a way to try at once. */
export function LinkBanners(props: {
  readonly notices: readonly LinkNotice[];
  readonly onReconnect?: (id: string) => void;
}) {
  return (
    <Each of={props.notices} key={(n: LinkNotice) => n.id}>
      {(notice) => (
        <Banner
          tone="warn"
          icon="moon"
          testID={`device-offline-${notice().id}`}
          actions={
            <Button
              label="Reconnect"
              size="sm"
              testID={`device-offline-reconnect-${notice().id}`}
              onPress={() => props.onReconnect?.(notice().id)}
            />
          }
        >
          <Text class="text-[13px] text-foreground">{notice().text}</Text>
        </Banner>
      )}
    </Each>
  );
}

function syncedText(note: SyncNote): string {
  const parts = [`${note.deviceName} reconnected`];
  if (note.events > 0) {
    parts.push(`Synced ${note.events} ${note.events === 1 ? "event" : "events"}`);
  }
  if (note.needsYou > 0) {
    parts.push(note.needsYou === 1 ? "1 item needs you" : `${note.needsYou} items need you`);
  }
  return parts.join(" · ");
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
            {syncedText(note())}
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
