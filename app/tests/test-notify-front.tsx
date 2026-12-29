import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { NotificationsSettings } from "../src/features/settings/notifications";
import { createFakeDevice } from "../src/shell/devices/fake-device";
import { createNotifySettingsHost } from "../src/shell/notifications";
import { createNotifiedDevices } from "../src/shell/notifications/session-notify";
import type { NotificationPermission, NotificationsPort } from "../src/shell/notifications";
import { Button } from "../src/ui";

/**
 * Notifications that start denied; the "system" turns them on while the app is behind, and
 * the window comes back to the front.
 */
function Harness() {
  const system = signal<NotificationPermission>("denied");
  const front = signal(true);
  const shown = signal<readonly string[]>([]);
  const requests = signal(0);
  const notifications: NotificationsPort = {
    permission: async () => system(),
    requestPermission: async () => {
      requests.set(requests() + 1);
      return system();
    },
    show: async (options) => {
      shown.set([...shown(), options.title]);
      return true;
    },
    onPress: () => () => undefined,
    setBadge: async () => undefined,
  };
  const store = new Map<string, string>();
  const local = createFakeDevice({ answer: () => ({ type: "done" }) });
  local.client.start();
  local.welcome();
  const devices = createNotifiedDevices(
    { localName: "This Mac", localClient: () => local.client, localVersion: () => "1.0.0", connect: async () => null },
    () => ({
      projects: () => [],
      projectDeviceNote: () => undefined,
      openProject: () => undefined,
      openAgent: () => undefined,
      openQuestion: () => undefined,
      openDevices: () => undefined,
    }),
    {
      notifications,
      storage: {
        getItem: async (key) => store.get(key) ?? null,
        setItem: async (key, value) => void store.set(key, value),
      },
      inFront: () => front(),
    },
  );
  void devices.start();
  const host = createNotifySettingsHost(devices.notifyHost, devices);
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row gap-2 flex-none">
        <Button testID="notify-system-on" label="Allow in system" onPress={() => system.set("granted")} />
        <Button testID="notify-back" label="Go behind" onPress={() => front.set(false)} />
        <Button testID="notify-front" label="Come back" onPress={() => front.set(true)} />
        <Button
          testID="notify-raise"
          label="Raise notice"
          onPress={() =>
            local.push({ type: "notice_raised", id: "n1", kind: "task_failed", project: "p1", title: "Checkout failed", body: "In Shop" })
          }
        />
      </View>
      <Text testID="notify-shown" class="text-[11px] text-fg-3 flex-none">{`shown:${shown().join(",")} requests:${requests()}`}</Text>
      <NotificationsSettings host={host} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
