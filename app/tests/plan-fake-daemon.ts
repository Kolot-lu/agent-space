import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, Command, PlanOverview, ServerMessage } from "../src/generated";
import { SAMPLE_PROJECT_ID } from "../src/api/sample-project";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { layoutPlanBoxes } from "./plan-fake-layout";
import {
  SAMPLE_PHASES,
  SAMPLE_TASKS,
  emptyPlanOverview,
  planOverviewWithoutForecast,
  planOverviewWithoutPhases,
  samplePlanOverview,
} from "./plan-sample";
import { sampleNodeDetail } from "./plan-sample-detail";
import type { Task } from "../src/generated";

export type PlanFakeState = {
  overview: PlanOverview;
  tasks: Task[];
  phaseFetches: number;
};

export type PlanFakeKind = boolean | "no-phases" | "no-forecast";

export function defaultPlanFakeState(
  empty: PlanFakeKind = false,
): PlanFakeState {
  const overview =
    empty === true
      ? emptyPlanOverview()
      : empty === "no-phases"
        ? planOverviewWithoutPhases()
        : empty === "no-forecast"
          ? planOverviewWithoutForecast()
          : samplePlanOverview();
  return {
    overview,
    tasks: SAMPLE_TASKS.map((task) => ({ ...task })),
    phaseFetches: 0,
  };
}

/**
 * In-memory daemon for Plan screen tests.
 */
export function bindPlanFakeDaemon(options: {
  readonly socket: FakeWebSocket;
  readonly state: PlanFakeState;
  readonly pushLive?: boolean;
  readonly refreshExpanded?: boolean;
}): {
  pushLiveNodes: () => void;
  pushPlanChanged: () => void;
} {
  const { socket, state } = options;
  let layouts = 0;

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function replyOk(id: number, output: object): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output: output as never },
    });
  }

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    handleClientMessage(data);
  };

  function handleClientMessage(raw: string): void {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      return;
    }
    if (message.type !== "request") {
      return;
    }
    handleCommand(message.id, message.command);
  }

  function handleCommand(id: number, command: Command): void {
    if (command.type === "list_agents") {
      replyOk(id, { type: "agents", agents: SAMPLE_AGENTS });
      return;
    }
    if (command.type === "list_tasks") {
      replyOk(id, { type: "tasks", tasks: state.tasks });
      return;
    }
    if (command.type === "get_plan_overview") {
      replyOk(id, { type: "plan_overview", overview: state.overview });
      return;
    }
    if (command.type === "get_plan_layout") {
      const collapsed = command.collapsed ?? [];
      replyOk(id, {
        type: "plan_layout",
        layout: {
          boxes: layoutPlanBoxes(
            state.overview.nodes.map((view) => view.node),
            collapsed,
          ),
        },
      });
      layouts += 1;
      if (options.pushLive === true && layouts === 1) {
        queueMicrotask(() => pushLiveNodes());
      }
      return;
    }
    if (command.type === "get_plan_node") {
      const detail = sampleNodeDetail(state.overview, command.node_id);
      if (detail == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "Plan node not found." },
          },
        });
        return;
      }
      replyOk(id, { type: "plan_node_detail", detail });
      return;
    }
    if (command.type === "get_plan_phase") {
      state.phaseFetches += 1;
      if (options.refreshExpanded === true && state.phaseFetches === 1) {
        queueMicrotask(() => {
          state.tasks = state.tasks.map((task) =>
            task.title === "Orders API"
              ? { ...task, title: "Orders API refreshed" }
              : task,
          );
          pushPlanChanged();
        });
      }
      const view = state.overview.phases.find(
        (item) => item.phase.id === command.phase_id,
      );
      const phase =
        view?.phase ??
        SAMPLE_PHASES.find((item) => item.id === command.phase_id);
      if (phase == null) {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "not_found", message: "Plan phase not found." },
          },
        });
        return;
      }
      replyOk(id, {
        type: "plan_phase_detail",
        detail: {
          view: view ?? { phase, progress: state.overview.product },
          tasks: state.tasks.filter((task) => task.phase_id === command.phase_id),
        },
      });
    }
  }

  function pushLiveNodes(): void {
    state.overview = samplePlanOverview(true);
    socket.simulateMessage(
      JSON.stringify({
        type: "event",
        event: { type: "plan_changed", project: SAMPLE_PROJECT_ID },
      }),
    );
  }

  function pushPlanChanged(): void {
    socket.simulateMessage(
      JSON.stringify({
        type: "event",
        event: { type: "plan_changed", project: SAMPLE_PROJECT_ID },
      }),
    );
  }

  return { pushLiveNodes, pushPlanChanged };
}
