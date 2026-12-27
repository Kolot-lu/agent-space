import { Notifications, Storage, lifecycle } from "nsh";
import { currentInstance } from "../../api/instance";

export type NotificationPermission = "default" | "granted" | "denied" | "unavailable";

/** The slice of `nsh` notifications this app uses. */
export type NotificationsPort = {
  readonly permission: () => Promise<NotificationPermission>;
  readonly requestPermission: () => Promise<NotificationPermission>;
  readonly show: (options: { id: string; title: string; body: string }) => Promise<boolean>;
  readonly onPress: (listener: (press: { id: string }) => void) => () => void;
};

/** The slice of `nsh` key-value storage this app uses. */
export type StoragePort = {
  readonly getItem: (key: string) => Promise<string | null>;
  readonly setItem: (key: string, value: string) => Promise<void>;
};

/** Real notifications; every call degrades to "unavailable" when the capability is missing. */
export const nshNotifications: NotificationsPort = {
  permission: () => Notifications.permission().catch(() => "unavailable" as const),
  requestPermission: () => Notifications.requestPermission().catch(() => "unavailable" as const),
  show: (options) => Notifications.show(options).catch(() => false),
  onPress: (listener) => {
    try {
      return Notifications.on("press", listener);
    } catch {
      return () => undefined;
    }
  },
};

export const nshStorage: StoragePort = {
  getItem: (key) => Storage.getItem(currentInstance().storagePrefix + key),
  setItem: (key, value) => Storage.setItem(currentInstance().storagePrefix + key, value),
};

/** The app window is in front: the in-app needs-you list already shows what happened. */
export const appInFront = (): boolean => lifecycle() === "active";
