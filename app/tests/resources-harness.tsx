import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  createCommandsStore,
  sampleSnapshot,
} from "../src/features/commands";
import { ResourcesSettings } from "../src/features/settings";
import type { Command } from "../src/generated";
import { SAMPLE_SESSION_POLICY, bindResourcesFakeDaemon } from "./resources-fake-daemon";
import { sampleResourceView } from "./resources-sample";

export type ResourcesHarnessView =
  | "personal"
  | "dedicated"
  | "manual"
  | "heavy"
  | "memLow"
  | "cpu"
  | "toast"
  /** A daemon from before the light lane: its view has no such field. */
  | "old";

/**
 * Fake-daemon Resources harness for interaction tests and screenshots.
 */
export function mountResourcesView(view: ResourcesHarnessView): void {
  function Harness() {
    const commandLog = signal("");
    const kind = view === "toast" || view === "old" ? "personal" : view;
    const state = {
      view: {
        ...sampleResourceView(kind),
        light_lane: view === "old" ? undefined : true,
      },
      session:
        view === "manual"
          ? {
              ...SAMPLE_SESSION_POLICY,
              worker_idle_minutes: 30,
              sleep_on_task_done: false,
              live_cap: { type: "manual" as const, cap: 4 },
            }
          : SAMPLE_SESSION_POLICY,
    };
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const fake = bindResourcesFakeDaemon({
      socket,
      state,
      onCommand: (command: Command) => {
        commandLog.set(`${commandLog()} ${JSON.stringify(command)}`);
      },
    });
    client.start();

    const commands = createCommandsStore();
    commands.seed({
      runs: [],
      snapshot: {
        ...sampleSnapshot({ ram: 42, cpu: 18, heavy: state.view.limits.heavy_cap }),
        limits: state.view.limits,
      },
    });
    commands.bindClient(client);

    return (
      <View testID="resources-harness" class="flex-1 bg-background">
        <ResourcesSettings store={commands} client={client} />
        <View
          testID="resources-push-changed"
          class="h-px w-px overflow-hidden"
          onPress={() => {
            state.view = {
              ...state.view,
              facts: { ...state.view.facts, on_battery: false },
              background: {
                state: "paused",
                reason: { reason: "cpu_busy", percent: 92 },
              },
            };
            fake.pushChanged();
          }}
        />
        <Text testID="resources-command-log" class="h-px opacity-0">
          {commandLog()}
        </Text>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
