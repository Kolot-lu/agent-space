import { expect, test } from "nsh/test";
import { openedClient } from "../../api/fake-client";
import { SAMPLE_PROJECT_ID } from "../../api/sample-project";
import { bindPlanFakeDaemon, defaultPlanFakeState } from "../../../tests/plan-fake-daemon";
import { PHASE_IDS, PLAN_IDS, samplePlanOverview } from "../../../tests/plan-sample";
import { dimmedIdsForPhase } from "./plan-phase";
import { defaultCollapsedIds, mapPlanNodes } from "../../api";
import { layoutPlanBoxes } from "../../../tests/plan-fake-layout";

test("phase filter dims nodes with no task in that phase", async () => {
  const { client, socket } = await openedClient();
  const overview = samplePlanOverview();
  bindPlanFakeDaemon({ socket, state: defaultPlanFakeState() });
  const collapsed = defaultCollapsedIds(overview.nodes);
  const boxes = layoutPlanBoxes(
    overview.nodes.map((view) => view.node),
    collapsed,
  );
  const visible = mapPlanNodes(overview.nodes, boxes);
  const dimmed = await dimmedIdsForPhase({
    client,
    projectId: SAMPLE_PROJECT_ID,
    phaseId: PHASE_IDS.orders,
    views: overview.nodes,
    visibleIds: visible.map((node) => node.id),
  });
  expect(dimmed.has(PLAN_IDS.root)).toBe(false);
  expect(dimmed.has(PLAN_IDS.orders)).toBe(false);
  expect(dimmed.has(PLAN_IDS.ordersApi)).toBe(false);
  expect(dimmed.has(PLAN_IDS.checkout)).toBe(false);
  expect(dimmed.has(PLAN_IDS.catalog)).toBe(true);
  expect(dimmed.has(PLAN_IDS.accounts)).toBe(true);
});
