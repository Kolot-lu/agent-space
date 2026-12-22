import {
  createDeviceSession,
  type DeviceSession,
  type DeviceSessionOptions,
} from "../devices/device-session";
import { openDeviceItem, type ItemOpener } from "../devices/open-item";
import { createNotifyHost, type NotifyHost } from "./host";
import { appInFront, nshNotifications, nshStorage } from "./ports";

/** What a pressed notification needs from the app session. */
export type NotifyOpener = ItemOpener & {
  /** Where device alerts (no project) go. */
  readonly openDevices: () => void;
};

/**
 * The device session with its OS-notification host: the host follows the device clients and
 * starts with the session. `opener` is read lazily, when a notification is pressed.
 */
export function createNotifiedDevices(
  options: Omit<DeviceSessionOptions, "onSync" | "onStart">,
  opener: () => NotifyOpener,
): DeviceSession & { readonly notifyHost: NotifyHost } {
  const devices: DeviceSession = createDeviceSession({
    ...options,
    onSync: () => host.sync(),
    onStart: () => void host.start(),
  });
  const host = createNotifyHost({
    notifications: nshNotifications,
    storage: nshStorage,
    focused: appInFront,
    registry: () => devices.registry,
    onOpen: (target) =>
      target.project === "" ? opener().openDevices() : openDeviceItem(opener(), target),
  });
  return Object.assign(devices, { notifyHost: host });
}
