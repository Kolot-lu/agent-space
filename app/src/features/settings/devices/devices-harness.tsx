import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createCommandsStore } from "../../commands";
import { AppSettingsShell } from "../app-settings-shell";
import { createDevicesFake, type DevicesFakeOptions } from "./devices-fake";
import { NOW } from "./devices-fixtures";

export type DevicesHarnessMode = "list" | "empty" | "add-error" | "view-only" | "shot";

const OPTIONS: Record<DevicesHarnessMode, DevicesFakeOptions> = {
  list: {},
  shot: {},
  empty: { empty: true, noClients: true },
  "add-error": { empty: true, addError: "wrong or expired pairing code" },
  "view-only": { empty: true, grant: "view_only" },
};

/** Devices screen inside the real app settings shell, on fakes. */
export function mountDevicesHarness(mode: DevicesHarnessMode): void {
  function Harness() {
    const fake = createDevicesFake(OPTIONS[mode]);
    const commands = createCommandsStore();
    const changes = signal(0);
    return (
      <View class="flex-1 bg-background">
        <If when={fake.daemon.ready()}>
          <AppSettingsShell
            client={fake.daemon.client}
            commands={commands}
            section="devices"
            onSectionChange={() => undefined}
            nowMs={NOW}
            devices={{ sidecar: fake.sidecar, onDevicesChanged: () => changes.set(changes() + 1) }}
          />
        </If>
        <If when={mode !== "shot"}>
          <Text testID="devices-harness-log" class="px-2 py-1 text-[11px] text-muted-foreground">
            {`${fake.sidecarLog()}\n${fake.daemon.commandLog()}\nchanges:${changes()}`}
          </Text>
        </If>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="Devices">
      <Harness />
    </Window>
  ));
}
