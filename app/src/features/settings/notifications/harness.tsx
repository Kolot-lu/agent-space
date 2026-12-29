import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, CommandOutput, NoticeKindDto, NotifyEventDto } from "../../../generated";
import { createToolingFake } from "../../tooling/tooling-fake";
import { createCommandsStore } from "../../commands";
import { AppSettingsShell } from "../app-settings-shell";
import type { NotifySettingsHost, OsPermission } from "./model";

export type NotificationsHarnessMode = "granted" | "denied" | "default";

const KINDS: readonly NoticeKindDto[] = [
  "needs_input",
  "task_failed",
  "phase_done",
  "task_done",
  "plan_done",
  "autonomy_stopped",
  "budget_exceeded",
];

const DEVICES = [
  { id: "this-device", name: "This Mac" },
  { id: "dev-vps", name: "vps-hetzner" },
];

/** Settings → Notifications inside the real shell, on a fake daemon and fake OS state. */
export function mountNotificationsHarness(mode: NotificationsHarnessMode): void {
  function Harness() {
    let events: NotifyEventDto[] = KINDS.map((kind) => ({ kind, enabled: kind !== "task_done" }));
    const daemon = createToolingFake("notify-harness", (command: Command): CommandOutput => {
      if (command.type === "set_notify_event") {
        events = events.map((e) => (e.kind === command.kind ? { ...e, enabled: command.enabled } : e));
      }
      return { type: "notify_settings", events };
    });
    const permission = signal<OsPermission>(mode === "granted" ? "granted" : mode);
    const off = signal<readonly string[]>(mode === "denied" ? ["dev-vps"] : []);
    const offline = signal(true);
    const requests = signal(0);
    const host: NotifySettingsHost = {
      devices: () => DEVICES,
      eventsDevice: () => DEVICES[0]!,
      clientOf: () => daemon.client,
      permission: () => permission(),
      requestPermission: async () => {
        requests.update((n) => n + 1);
        permission.set("granted");
      },
      refreshPermission: async () => undefined,
      osOn: (id) => !off().includes(id),
      setOsOn: (id, on) => off.set(on ? off().filter((x) => x !== id) : [...off(), id]),
      offlineOn: () => offline(),
      setOfflineOn: (on) => offline.set(on),
    };
    return (
      <View class="flex-1 bg-background">
        <If when={daemon.ready()}>
          <AppSettingsShell
            client={daemon.client}
            commands={createCommandsStore()}
            section="notifications"
            onSectionChange={() => undefined}
            notifications={host}
          />
        </If>
        <Text testID="notify-harness-log" class="absolute h-px w-px opacity-0">
          {() => `requests:${requests()} off:${off().join(",")}\n${daemon.commandLog()}`}
        </Text>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="Notifications">
      <Harness />
    </Window>
  ));
}
