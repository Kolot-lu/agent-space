import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar } from "../src/api";
import { sampleSnapshot } from "../src/features/commands";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { Command, CommandOutput, Project } from "../src/generated";
import { createAppSession } from "../src/shell/app-session";
import { AppShell } from "../src/shell/app-shell";
import { createFakeDevice, type FakeDevice } from "../src/shell/devices/fake-device";
import { VPS } from "../src/shell/devices/fixtures";
import { LOCAL_DEVICE } from "../src/shell/devices/model";
import { Button } from "../src/ui";
import { shellAnswer } from "./shell-pages-harness";

const LOCAL_PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "10000000-0000-4000-8000-000000000000",
  name: "desk",
  repos: [],
};
const REMOTE_PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "20000000-0000-4000-8000-000000000000",
  name: "shop-api",
  repos: [],
};

function daemon(own: Project, ram: number) {
  return (command: Command): CommandOutput => {
    switch (command.type) {
      case "list_projects":
        return { type: "projects", projects: [own] };
      case "list_feed":
        return { type: "feed", entries: [] };
      case "get_system_load":
        return { type: "system_load", snapshot: sampleSnapshot({ ram, cpu: 7, heavy: 2, queued: 0 }) };
      default:
        return shellAnswer(command);
    }
  };
}

function started(fake: FakeDevice): FakeDevice {
  fake.client.start();
  setTimeout(() => fake.welcome(), 10);
  return fake;
}

const pause = () => new Promise((resolve) => setTimeout(resolve, 60));

/**
 * The app with one other device whose link the buttons cut and restore. `open` starts with
 * the other device's project on screen; otherwise this computer's, and a button opens it.
 */
export function mountLostLink(open: "remote" | "local"): void {
  function Harness() {
    const ready = signal(false);
    const local = started(createFakeDevice({ answer: daemon(LOCAL_PROJECT, 62) }));
    const sidecar = createFakeSidecar({
      devices: [VPS],
      statuses: { [VPS.id]: { state: "online", path: "iroh_direct", rtt_ms: 38 } },
    });
    let remote: FakeDevice | null = null;
    const session = createAppSession(undefined, {
      connect: async () => ({ sidecar, token: "t" }),
      createClient: (device, hooks) => {
        remote = started(
          createFakeDevice({
            device: device.id,
            answer: daemon(REMOTE_PROJECT, 33),
            onWelcome: hooks.onWelcome,
            onOutcome: hooks.onOutcome,
          }),
        );
        return remote.client;
      },
    });
    session.doctorLoading.set(false);
    session.status.set("open");
    session.localClient.set(local.client);
    session.clientRef.set(local.client);

    void (async () => {
      await pause();
      session.activateDevice(LOCAL_DEVICE);
      session.refreshProjects();
      await pause();
      await pause();
      session.openProject(open === "local" ? LOCAL_PROJECT : REMOTE_PROJECT);
      ready.set(true);
    })();

    return (
      <View class="flex-1 bg-background">
        <View class="flex-row gap-2 px-2 py-1">
          <Button
            label="Cut"
            size="sm"
            testID="link-cut"
            onPress={() => {
              sidecar.emit({ type: "device_status_changed", device: VPS.id, status: { state: "connecting" } });
              remote!.drop();
            }}
          />
          <Button
            label="Restore"
            size="sm"
            testID="link-restore"
            onPress={() => {
              sidecar.emit({
                type: "device_status_changed",
                device: VPS.id,
                status: { state: "online", path: "iroh_direct", rtt_ms: 38 },
              });
              remote!.welcome();
            }}
          />
          <Button
            label="Open remote"
            size="sm"
            testID="link-open-remote"
            onPress={() => session.openProject(REMOTE_PROJECT)}
          />
        </View>
        <If when={ready()}>
          <AppShell session={session} />
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
