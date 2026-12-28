import { Text, View, effect, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar } from "../src/api";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { Command, CommandOutput, Project } from "../src/generated";
import { createAppSession } from "../src/shell/app-session";
import { AppShell } from "../src/shell/app-shell";
import { createFakeDevice, type FakeDevice } from "../src/shell/devices/fake-device";
import { VPS } from "../src/shell/devices/fixtures";
import { LOCAL_DEVICE } from "../src/shell/devices/model";
import { shellAnswer } from "./shell-pages-harness";

const withImage = (id: string, name: string): Project => ({
  ...SAMPLE_WORKSPACE_PROJECT,
  id,
  name,
  root: `/srv/${name}`,
  icon: { kind: "image", url: `${id}.png` },
  repos: [],
});

const LOCAL_PROJECT = withImage("10000000-0000-4000-8000-000000000000", "desk");
const REMOTE_PROJECT = withImage("20000000-0000-4000-8000-000000000000", "shop-api");

/** A daemon that has one project, with an icon that names the daemon. */
function daemon(own: Project, mime: string) {
  return (command: Command): CommandOutput => {
    if (command.type === "list_projects") {
      return { type: "projects", projects: [own] };
    }
    if (command.type === "get_project_icon") {
      return command.id === own.id
        ? { type: "project_icon", mime, data_base64: "AAAA" }
        : { type: "done" };
    }
    return shellAnswer(command);
  };
}

function started(fake: FakeDevice): FakeDevice {
  fake.client.start();
  setTimeout(() => fake.welcome(), 10);
  return fake;
}

const pause = () => new Promise((resolve) => setTimeout(resolve, 60));

/** The Commands screen of the app with a project of `open` open, one device besides this one. */
export function mountRemoteShell(open: "local" | "remote"): void {
  function Harness() {
    const ready = signal(false);
    const icons = signal("");
    const local = started(createFakeDevice({ answer: daemon(LOCAL_PROJECT, "image/local") }));
    const session = createAppSession(undefined, {
      connect: async () => ({
        sidecar: createFakeSidecar({
          devices: [VPS],
          statuses: { [VPS.id]: { state: "online", path: "iroh_direct", rtt_ms: 38 } },
        }),
        token: "t",
      }),
      createClient: (device, hooks) =>
        started(
          createFakeDevice({
            device: device.id,
            answer: daemon(REMOTE_PROJECT, "image/remote"),
            onWelcome: hooks.onWelcome,
            onOutcome: hooks.onOutcome,
          }),
        ).client,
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
      session.screen.set("commands");
      ready.set(true);
    })();

    effect(() => {
      const cache = session.iconCache();
      if (!ready() || cache == null) {
        return;
      }
      void Promise.all([
        cache.getDataUrl(LOCAL_PROJECT.id),
        cache.getDataUrl(REMOTE_PROJECT.id),
      ]).then(([here, there]) => icons.set(`icons ${here} ${there}`));
    });

    return (
      <View class="flex-1 bg-background">
        <Text testID="remote-shell-icons">{icons()}</Text>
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
