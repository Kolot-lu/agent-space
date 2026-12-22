import { signal } from "nsh";
import type { StoragePort } from "./ports";

const KEY = "kas.notify.os";
const OFFLINE_KEY = "kas.notify.device-offline";

/** Per-device OS switches and the local "device offline" switch, kept on this laptop. */
export function createOsPrefs(storage: StoragePort) {
  const off = signal<readonly string[]>([]);
  const offlineOn = signal(true);

  async function load(): Promise<void> {
    try {
      const raw = await storage.getItem(KEY);
      off.set(raw == null ? [] : (JSON.parse(raw) as string[]));
      offlineOn.set((await storage.getItem(OFFLINE_KEY)) !== "off");
    } catch {
      // Unreadable storage keeps the defaults: everything on.
    }
  }

  const isOn = (device: string): boolean => !off().includes(device);

  function setOn(device: string, on: boolean): void {
    off.set(on ? off().filter((id) => id !== device) : [...new Set([...off(), device])]);
    void storage.setItem(KEY, JSON.stringify(off()));
  }

  function setOfflineOn(on: boolean): void {
    offlineOn.set(on);
    void storage.setItem(OFFLINE_KEY, on ? "on" : "off");
  }

  return { load, isOn, setOn, offlineOn, setOfflineOn };
}

export type OsPrefs = ReturnType<typeof createOsPrefs>;
