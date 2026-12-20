import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import {
  defaultCollapsedIds,
  mapPlanNodes,
  deletePlanNode,
  deletePlanPhase,
  getPlanLayout,
  getPlanNode,
  getPlanOverview,
  getPlanPhase,
  getPlanProgress,
  linkPlanNodes,
  setTaskPlan,
  unlinkPlanNodes,
  upsertPlanNode,
  upsertPlanPhase,
} from "./plan";
import type { PlanNode, PlanNodeInput, PlanOverview, PlanPhase } from "../generated";
import { SAMPLE_PROJECT_ID } from "./sample-project";

const NODE_ID = "22222222-2222-4222-8222-222222222222";
const PHASE_ID = "33333333-3333-4333-8333-333333333333";
const TASK_ID = "44444444-4444-4444-8444-444444444444";

const EMPTY_PROGRESS = {
  status: "empty" as const,
  percent: 0,
  tasks_total: 0,
  tasks_done: 0,
  hours_total: 0,
  hours_done: 0,
};

const NODE: PlanNode = {
  id: NODE_ID,
  project_id: SAMPLE_PROJECT_ID,
  kind: "product",
  title: "Product",
  description: "",
  stack: [],
  paths: [],
  decisions: [],
  order: 0,
  reconciliation_accepted: false,
  created_at: 0,
  updated_at: 0,
};

const INPUT: PlanNodeInput = {
  kind: "area",
  title: "Area",
  description: "",
  stack: [],
  paths: [],
  decisions: [],
  parent: NODE_ID,
};

const OVERVIEW: PlanOverview = {
  nodes: [{ node: NODE, progress: EMPTY_PROGRESS, roles: [] }],
  edges: [],
  phases: [],
  product: EMPTY_PROGRESS,
  product_forecast: {
    p50_hours: 12,
    p85_hours: 12,
    samples: 0,
    confidence: "low",
  },
};

test("plan read commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const overviewPending = getPlanOverview(client, SAMPLE_PROJECT_ID, 2);
  const overviewCommand = await exchange(socket, overviewPending, {
    status: "success",
    output: { type: "plan_overview", overview: OVERVIEW },
  });
  expect(overviewCommand).toEqual({
    type: "get_plan_overview",
    project_id: SAMPLE_PROJECT_ID,
    depth: 2,
  });

  const nodePending = getPlanNode(client, SAMPLE_PROJECT_ID, NODE_ID);
  const nodeCommand = await exchange(socket, nodePending, {
    status: "success",
    output: {
      type: "plan_node_detail",
      detail: {
        view: { node: NODE, progress: EMPTY_PROGRESS, roles: [] },
        breadcrumb: [{ id: NODE_ID, title: "Product" }],
        children: [],
        tasks: [],
        edges: [],
        decisions: [],
      },
    },
  });
  expect(nodeCommand).toEqual({
    type: "get_plan_node",
    project_id: SAMPLE_PROJECT_ID,
    node_id: NODE_ID,
  });

  const phase: PlanPhase = {
    id: PHASE_ID,
    project_id: SAMPLE_PROJECT_ID,
    number: 1,
    name: "P1",
    goal: "ship",
    exit_criteria: ["done"],
    created_at: 0,
  };
  const phasePending = getPlanPhase(client, SAMPLE_PROJECT_ID, PHASE_ID);
  const phaseCommand = await exchange(socket, phasePending, {
    status: "success",
    output: {
      type: "plan_phase_detail",
      detail: {
        view: { phase, progress: EMPTY_PROGRESS },
        tasks: [],
      },
    },
  });
  expect(phaseCommand).toEqual({
    type: "get_plan_phase",
    project_id: SAMPLE_PROJECT_ID,
    phase_id: PHASE_ID,
  });

  const progressPending = getPlanProgress(client, SAMPLE_PROJECT_ID);
  const progressCommand = await exchange(socket, progressPending, {
    status: "success",
    output: {
      type: "plan_progress",
      report: {
        product: EMPTY_PROGRESS,
        phases: [],
        product_forecast: OVERVIEW.product_forecast,
      },
    },
  });
  expect(progressCommand).toEqual({
    type: "get_plan_progress",
    project_id: SAMPLE_PROJECT_ID,
  });

  const layoutPending = getPlanLayout(client, SAMPLE_PROJECT_ID, [NODE_ID]);
  const layoutCommand = await exchange(socket, layoutPending, {
    status: "success",
    output: {
      type: "plan_layout",
      layout: { boxes: [{ id: NODE_ID, x: 0, y: 0, w: 220, h: 64 }] },
    },
  });
  expect(layoutCommand).toEqual({
    type: "get_plan_layout",
    project_id: SAMPLE_PROJECT_ID,
    collapsed: [NODE_ID],
  });
});

test("plan write commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const upsertPending = upsertPlanNode(client, {
    projectId: SAMPLE_PROJECT_ID,
    input: INPUT,
  });
  const upsertCommand = await exchange(socket, upsertPending, {
    status: "success",
    output: { type: "plan_node", node: { ...NODE, kind: "area", title: "Area" } },
  });
  expect(upsertCommand).toEqual({
    type: "upsert_plan_node",
    project_id: SAMPLE_PROJECT_ID,
    input: INPUT,
  });

  const deletePending = deletePlanNode(client, SAMPLE_PROJECT_ID, NODE_ID, true);
  const deleteCommand = await exchange(socket, deletePending, {
    status: "success",
    output: { type: "plan_deleted", deleted: { count: 2 } },
  });
  expect(deleteCommand).toEqual({
    type: "delete_plan_node",
    project_id: SAMPLE_PROJECT_ID,
    node_id: NODE_ID,
    cascade: true,
  });

  const edge = { from: NODE_ID, to: PHASE_ID, kind: "depends_on" as const };
  const linkPending = linkPlanNodes(client, SAMPLE_PROJECT_ID, edge);
  const linkCommand = await exchange(socket, linkPending, {
    status: "success",
    output: { type: "done" },
  });
  expect(linkCommand).toEqual({
    type: "link_plan_nodes",
    project_id: SAMPLE_PROJECT_ID,
    edge,
  });

  const unlinkPending = unlinkPlanNodes(client, SAMPLE_PROJECT_ID, edge);
  const unlinkCommand = await exchange(socket, unlinkPending, {
    status: "success",
    output: { type: "done" },
  });
  expect(unlinkCommand).toEqual({
    type: "unlink_plan_nodes",
    project_id: SAMPLE_PROJECT_ID,
    edge,
  });

  const phaseInput = {
    number: 1,
    name: "P1",
    goal: "ship",
    exit_criteria: ["done"],
  };
  const phasePending = upsertPlanPhase(client, {
    projectId: SAMPLE_PROJECT_ID,
    input: phaseInput,
  });
  const phaseCommand = await exchange(socket, phasePending, {
    status: "success",
    output: {
      type: "plan_phase",
      phase: {
        id: PHASE_ID,
        project_id: SAMPLE_PROJECT_ID,
        number: 1,
        name: "P1",
        goal: "ship",
        exit_criteria: ["done"],
        created_at: 0,
      },
    },
  });
  expect(phaseCommand).toEqual({
    type: "upsert_plan_phase",
    project_id: SAMPLE_PROJECT_ID,
    input: phaseInput,
  });

  const deletePhasePending = deletePlanPhase(client, {
    projectId: SAMPLE_PROJECT_ID,
    phaseId: PHASE_ID,
  });
  const deletePhaseCommand = await exchange(socket, deletePhasePending, {
    status: "success",
    output: { type: "done" },
  });
  expect(deletePhaseCommand).toEqual({
    type: "delete_plan_phase",
    project_id: SAMPLE_PROJECT_ID,
    phase_id: PHASE_ID,
  });

  const setPending = setTaskPlan(client, {
    projectId: SAMPLE_PROJECT_ID,
    taskId: TASK_ID,
    phaseId: PHASE_ID,
    nodeIds: [NODE_ID],
    estimate: { size: "m" },
  });
  const setCommand = await exchange(socket, setPending, {
    status: "success",
    output: {
      type: "task",
      task: {
        id: TASK_ID,
        project_id: SAMPLE_PROJECT_ID,
        phase_id: PHASE_ID,
        title: "Ship",
        spec: { description: "", steps: [], files: [], acceptance: [] },
        role: "core",
        status: { type: "todo" },
        depends_on: [],
        active_ms: 0,
      },
    },
  });
  expect(setCommand).toEqual({
    type: "set_task_plan",
    project_id: SAMPLE_PROJECT_ID,
    task_id: TASK_ID,
    phase_id: PHASE_ID,
    node_ids: [NODE_ID],
    estimate: { size: "m" },
  });
});

test("mapPlanNodes joins overview nodes with layout boxes", () => {
  const mapped = mapPlanNodes(OVERVIEW.nodes, [
    { id: NODE_ID, x: 10, y: 20, w: 220, h: 64 },
  ]);
  expect(mapped).toEqual([
    {
      id: NODE_ID,
      parent: null,
      title: "Product",
      kind: "product",
      status: "empty",
      percent: 0,
      role: "",
      x: 10,
      y: 20,
      w: 220,
      h: 64,
    },
  ]);
  expect(defaultCollapsedIds(OVERVIEW.nodes)).toEqual([]);
});
