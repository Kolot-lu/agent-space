import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import { PlanScreen, createPlanController } from "../src/features/plan";
import { AgentsSidebar, SAMPLE_AGENTS } from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
import { Button } from "../src/ui";
import {
  bindPlanFakeDaemon,
  defaultPlanFakeState,
  type PlanFakeKind,
} from "./plan-fake-daemon";
import { PLAN_NOW_MS } from "./plan-sample";

export type PlanHarnessView =
  | "map"
  | "empty"
  | "live"
  | "live-clock"
  | "no-phases"
  | "no-forecast"
  | "phases-live"
  | "busy"
  | "column";

function fakeKind(view: PlanHarnessView): PlanFakeKind {
  if (view === "empty") {
    return true;
  }
  if (view === "phases-live") {
    return "busy";
  }
  if (view === "no-phases" || view === "no-forecast" || view === "busy" || view === "column") {
    return view;
  }
  return false;
}

/**
 * Fake-daemon Plan harness for interaction tests and screenshots.
 */
export function mountPlanView(view: PlanHarnessView): void {
  function Harness() {
    const project = sampleProject();
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const state = defaultPlanFakeState(fakeKind(view));
    const daemon = bindPlanFakeDaemon({
      socket,
      state,
      pushLive: view === "live" || view === "live-clock",
    });
    const shown = signal("");
    /** A task moves on: the daemon saves it and the plan's figures change. */
    function finishOrders(): void {
      state.tasks = state.tasks.map((task) =>
        task.title === "Orders API" ? { ...task, title: "Orders API done", status: { type: "done" } } : task,
      );
      daemon.pushPlanChanged();
    }
    client.start();
    const controller = createPlanController({
      getClient: () => client,
      getProjectId: () => project.id,
      nowMs: view === "live-clock" ? () => Date.now() : () => PLAN_NOW_MS,
    });
    return (
      <View testID="plan-harness" class="flex-1 flex-col bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand={false}
          devMode={false}
          project={project}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onPanic={() => undefined}
        />
        <If when={view === "phases-live"}>
          <View class="flex-row px-2 py-1">
            <Button label="Finish a task" size="sm" testID="plan-finish-task" onPress={finishOrders} />
          </View>
        </If>
        <Text testID="plan-harness-shown">{shown()}</Text>
        <View class="flex-1 flex-row min-h-0">
          <AgentsSidebar
            project={project}
            agents={SAMPLE_AGENTS}
            selection={{ type: "plan" }}
          />
          <PlanScreen
            project={project}
            client={client}
            controller={controller}
            waiting={view === "busy" ? 2 : 0}
            onShowWaiting={() => shown.set("Feed opened")}
          />
        </View>
      </View>
    );
  }

  mount(() => <Window id="main">{Harness}</Window>);
}
