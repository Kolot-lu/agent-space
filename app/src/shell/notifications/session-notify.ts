import { computed, effect, untracked } from "nsh";
import {
  createDeviceSession,
  type DeviceSession,
  type DeviceSessionOptions,
} from "../devices/device-session";
import { openDeviceItem, type ItemOpener } from "../devices/open-item";
import { createNotifyHost, type NotifyHost } from "./host";
import {
  appInFront,
  nshNotifications,
  nshStorage,
  type NotificationsPort,
  type StoragePort,
} from "./ports";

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
  /** Test seam: replaces the system's notifications and storage. */
  ports: {
    readonly notifications?: NotificationsPort;
    readonly storage?: StoragePort;
    /** Replaces "the window is in front"; reactive, like the system's. */
    readonly inFront?: () => boolean;
  } = {},
): DeviceSession & { readonly notifyHost: NotifyHost } {
  const devices: DeviceSession = createDeviceSession({
    ...options,
    onSync: () => host.sync(),
    onStart: () => void host.start(),
  });
  const inFront = ports.inFront ?? appInFront;
  const host = createNotifyHost({
    notifications: ports.notifications ?? nshNotifications,
    storage: ports.storage ?? nshStorage,
    focused: inFront,
    registry: () => devices.registry,
    onOpen: (target) =>
      target.project === "" ? opener().openDevices() : openDeviceItem(opener(), target),
  });
  // The user may have changed the permission in System Settings: read it again, without
  // asking, whenever the window comes back to the front.
  effect(() => {
    if (inFront()) {
      void untracked(() => host.refreshPermission());
    }
  });
  // The icon's number is the list "Needs you" shows, so the two never differ.
  const waiting = computed(() => devices.needsYou().length);
  effect(() => host.showWaiting(waiting()));
  return Object.assign(devices, { notifyHost: host });
}
