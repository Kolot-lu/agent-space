import type { NotifySettingsHost } from "../../features/settings";
import type { DeviceSession } from "../devices/device-session";
import { ALL_DEVICES, LOCAL_DEVICE } from "../devices/model";
import type { NotifyHost } from "./host";

/** Connects the Settings → Notifications screen to the shell's devices and notification host. */
export function createNotifySettingsHost(host: NotifyHost, devices: DeviceSession): NotifySettingsHost {
  const registry = devices.registry;
  const all = () => registry.entries().map((entry) => ({ id: entry.id, name: entry.name }));
  return {
    devices: all,
    eventsDevice: () => {
      const wanted = devices.filter() === ALL_DEVICES ? LOCAL_DEVICE : devices.filter();
      return all().find((device) => device.id === wanted) ?? all()[0]!;
    },
    clientOf: (id) => registry.client(id),
    permission: () => host.permission(),
    requestPermission: () => host.requestPermission(),
    refreshPermission: () => host.refreshPermission(),
    osOn: (id) => host.prefs.isOn(id),
    setOsOn: (id, on) => host.prefs.setOn(id, on),
    offlineOn: () => host.prefs.offlineOn(),
    setOfflineOn: (on) => host.prefs.setOfflineOn(on),
  };
}
