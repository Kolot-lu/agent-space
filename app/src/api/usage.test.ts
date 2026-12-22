import { expect, test } from "nsh/test";
import type { BudgetInputDto, BudgetStatusDto, UsageSummaryDto } from "../generated";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";
import {
  deleteBudget,
  getUsageSummary,
  listBudgets,
  saveBudget,
} from "./usage";

const SUMMARY: UsageSummaryDto = {
  today: 1100,
  this_week: 6400,
  rows: [],
  daily: [],
  output_raw_bytes: 0,
  output_delivered_bytes: 0,
};

const BUDGET: BudgetStatusDto = {
  budget: {
    id: "00000000-0000-0000-0000-00000000000b",
    scope: { kind: "all_projects" },
    period: "day",
    max_tokens: 100,
  },
  used: 40,
  percent: 40,
  level: "ok",
  period_start: 0,
};

const INPUT: BudgetInputDto = {
  scope: { kind: "project", project: "11111111-1111-4111-8111-111111111111" },
  period: "week",
  max_tokens: 5000,
};

const PROJECT = "11111111-1111-4111-8111-111111111111";

test("getUsageSummary sends window and group and returns the summary", async () => {
  await expectSummary({ window: "today", group: "role" }, {
    type: "get_usage_summary",
    window: "today",
    group: "role",
  });
});

test("getUsageSummary includes project when asked for one project", async () => {
  await expectSummary(
    { project: PROJECT, window: "this_week", group: "task" },
    {
      type: "get_usage_summary",
      project: PROJECT,
      window: "this_week",
      group: "task",
    },
  );
});

test("listBudgets omits project when listing every budget", async () => {
  await expectBudgets(undefined, { type: "list_budgets" });
});

test("listBudgets sends project when listing one project", async () => {
  await expectBudgets(PROJECT, { type: "list_budgets", project: PROJECT });
});

test("saveBudget sends the input and returns the budget", async () => {
  const { client, socket } = await openedClient();
  const pending = saveBudget(client, INPUT);
  const command = await exchange(socket, pending, {
    status: "success",
    output: {
      type: "budget",
      budget: { ...BUDGET.budget, ...INPUT, id: BUDGET.budget.id },
    },
  });
  expect(command).toEqual({ type: "save_budget", input: INPUT });
  await expect(pending).resolves.toMatchObject({ max_tokens: 5000 });
  client.dispose();
});

test("deleteBudget sends the id", async () => {
  const { client, socket } = await openedClient();
  const pending = deleteBudget(client, BUDGET.budget.id);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "done" },
  });
  expect(command).toEqual({ type: "delete_budget", id: BUDGET.budget.id });
  await pending;
  client.dispose();
});

test("usage commands surface daemon failure messages", async () => {
  await expectFailure(
    (client) => getUsageSummary(client, { window: "all", group: "model" }),
    "usage store unavailable",
  );
  await expectFailure((client) => listBudgets(client), "budgets unavailable");
  await expectFailure((client) => saveBudget(client, INPUT), "budget rejected");
  await expectFailure(
    (client) => deleteBudget(client, BUDGET.budget.id),
    "budget missing",
  );
});

async function expectSummary(
  query: Parameters<typeof getUsageSummary>[1],
  expected: unknown,
): Promise<void> {
  const { client, socket } = await openedClient();
  const pending = getUsageSummary(client, query);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "usage_summary", summary: SUMMARY },
  });
  expect(command).toEqual(expected);
  await expect(pending).resolves.toEqual(SUMMARY);
  client.dispose();
}

async function expectBudgets(
  project: string | undefined,
  expected: unknown,
): Promise<void> {
  const { client, socket } = await openedClient();
  const pending =
    project == null ? listBudgets(client) : listBudgets(client, project);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "budgets", statuses: [BUDGET] },
  });
  expect(command).toEqual(expected);
  await expect(pending).resolves.toEqual([BUDGET]);
  client.dispose();
}

async function expectFailure(
  run: (
    client: Awaited<ReturnType<typeof openedClient>>["client"],
  ) => Promise<unknown>,
  message: string,
): Promise<void> {
  const { client, socket } = await openedClient();
  await expectDaemonFailure(socket, run(client), message);
  client.dispose();
}
