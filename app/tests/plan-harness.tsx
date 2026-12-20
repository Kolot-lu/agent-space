import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import { sampleProject } from "../src/api/sample-project";
import { PlanScreen, createPlanController } from "../src/features/plan";
import { AgentsSidebar, SAMPLE_AGENTS } from "../src/features/workspace";
import { TopBar } from "../src/shell/top-bar";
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
  | "phases-refresh";

function fakeKind(view: PlanHarnessView): PlanFakeKind {
  if (view === "empty") {
    return true;
  }
  if (view === "no-phases" || view === "no-forecast") {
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
    bindPlanFakeDaemon({
      socket,
      state: defaultPlanFakeState(fakeKind(view)),
      pushLive: view === "live" || view === "live-clock",
      refreshExpanded: view === "phases-refresh",
    });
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
          showProjects={false}
          project={project}
          onProviders={() => undefined}
          onSettings={() => undefined}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onPanic={() => undefined}
        />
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
          />
        </View>
      </View>
    );
  }

  mount(() => <Window id="main">{Harness}</Window>);
}
