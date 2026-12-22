import { expect, test } from "nsh/test";
import { openedClient, wait } from "../api/fake-client";
import type { Command } from "../generated";
import { createUsageSession } from "./usage-session";

const SUMMARY = {
  today: 1100,
  this_week: 6400,
  rows: [],
  daily: [],
  output_raw_bytes: 0,
  output_delivered_bytes: 0,
};

test("createUsageSession seed", () => {
  const session = createUsageSession();
  expect(session.summary()).toBe(null);
  session.seed(SUMMARY, []);
  expect(session.summary()?.today).toBe(1100);
  session.dispose();
});

test("usage_changed and usage_budget reload summary and budgets", async () => {
  const loaded = await loadSession();
  expect(loaded.session.summary()?.today).toBe(1100);

  await expectReload(loaded.socket, {
    type: "usage_changed",
    project: "11111111-1111-4111-8111-111111111111",
  });
  await expectReload(loaded.socket, {
    type: "usage_budget",
    project: "11111111-1111-4111-8111-111111111111",
    status: {
      budget: {
        id: "00000000-0000-0000-0000-00000000000b",
        scope: { kind: "all_projects" },
        period: "day",
        max_tokens: 100,
      },
      used: 82,
      percent: 82,
      level: "warning",
      period_start: 0,
    },
  });
  loaded.session.dispose();
  loaded.client.dispose();
});

test("unrelated events do not reload usage", async () => {
  const loaded = await loadSession();
  const sent = loaded.socket.sent.length;
  const socket = loaded.socket;
  const session = loaded.session;
  const client = loaded.client;
  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: { type: "account_usage_changed", provider: "claude" },
    }),
  );
  await wait(20);
  expect(socket.sent.length).toBe(sent);
  session.dispose();
  client.dispose();
});

async function loadSession(): Promise<{
  client: Awaited<ReturnType<typeof openedClient>>["client"];
  socket: Awaited<ReturnType<typeof openedClient>>["socket"];
  session: ReturnType<typeof createUsageSession>;
}> {
  const { client, socket } = await openedClient();
  const session = createUsageSession();
  const pending = session.load(client);
  await wait(20);
  replyPending(socket);
  await pending;
  return { client, socket, session };
}

async function expectReload(
  socket: {
    sent: string[];
    simulateMessage: (data: string) => void;
  },
  event: unknown,
): Promise<void> {
  const before = socket.sent.length;
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
  await wait(20);
  expect(socket.sent.length).toBeGreaterThan(before);
  replyPending(socket);
  await wait(20);
}

function replyPending(socket: {
  sent: string[];
  simulateMessage: (data: string) => void;
}): void {
  for (const payload of socket.sent) {
    const request = JSON.parse(payload) as {
      type: string;
      id?: number;
      command?: Command;
    };
    if (request.type !== "request" || request.id == null || request.command == null) {
      continue;
    }
    if (request.command.type === "get_usage_summary") {
      socket.simulateMessage(
        JSON.stringify({
          type: "response",
          id: request.id,
          outcome: {
            status: "success",
            output: { type: "usage_summary", summary: SUMMARY },
          },
        }),
      );
    }
    if (request.command.type === "list_budgets") {
      socket.simulateMessage(
        JSON.stringify({
          type: "response",
          id: request.id,
          outcome: {
            status: "success",
            output: { type: "budgets", statuses: [] },
          },
        }),
      );
    }
  }
}
