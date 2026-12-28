import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar } from "../src/api";
import { sampleSnapshot } from "../src/features/commands";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { AgentEvent, AgentId, Command, CommandOutput, FeedEntryDto, Project } from "../src/generated";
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

/** A short history, newest first as the daemon pages it. */
function history(project: Project): FeedEntryDto[] {
  return [3, 2, 1].map((step) => ({
    id: `30000000-0000-4000-8000-00000000000${step}`,
    project: project.id,
    at: Date.UTC(2026, 0, 1, 12, step),
    kind: { kind: "status" },
    text: `${project.name} step ${step} of 40`,
  }));
}

/** What the coordinator has said so far. */
function transcript(project: Project, agent: AgentId, after: number): AgentEvent[] {
  return [1, 2, 3]
    .filter((seq) => seq > after)
    .map((seq) => ({
      agent_id: agent,
      seq,
      at: Date.UTC(2026, 0, 1, 12, 10 + seq),
      kind: { type: "user_message", text: `${project.name} prompt ${seq} of 3` },
    }));
}

function daemon(own: Project, ram: number) {
  return (command: Command): CommandOutput => {
    switch (command.type) {
      case "list_projects":
        return { type: "projects", projects: [own] };
      case "list_agents":
        return { type: "agents", agents: SAMPLE_AGENTS.map((a) => ({ ...a, project_id: own.id })) };
      case "tail_events":
        return { type: "agent_events", events: transcript(own, command.agent, command.after_seq) };
      case "list_feed":
        return { type: "feed", entries: history(own) };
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
            label="Open local"
            size="sm"
            testID="link-open-local"
            onPress={() => session.openProject(LOCAL_PROJECT)}
          />
          <Button label="Reload list" size="sm" testID="link-reload" onPress={session.refreshProjects} />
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
