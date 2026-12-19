import { expect, test } from "nsh/test";
import { openedClient, wait } from "../api/fake-client";
import { SAMPLE_ACCOUNT_USAGE_CLAUDE } from "./usage-sample";
import { createAccountUsageSession } from "./account-usage-session";

test("createAccountUsageSession seed", () => {
  const session = createAccountUsageSession();
  expect(session.usage()).toEqual([]);
  session.seed([SAMPLE_ACCOUNT_USAGE_CLAUDE]);
  expect(session.usage()).toHaveLength(1);
  session.seed([]);
  expect(session.usage()).toEqual([]);
  session.dispose();
});

test("account_usage_changed refetches list_account_usage", async () => {
  const { client, socket } = await openedClient();
  const session = createAccountUsageSession();
  const loaded = session.load(client);
  await wait(10);
  replyUsage(socket, [SAMPLE_ACCOUNT_USAGE_CLAUDE]);
  await loaded;
  expect(session.usage()).toHaveLength(1);

  socket.simulateMessage(
    JSON.stringify({
      type: "event",
      event: { type: "account_usage_changed", provider: "claude" },
    }),
  );
  await wait(10);
  const request = JSON.parse(socket.sent[socket.sent.length - 1]!) as {
    command: { type: string };
  };
  expect(request.command.type).toBe("list_account_usage");
  replyUsage(socket, []);
  await wait(10);
  expect(session.usage()).toEqual([]);
  session.dispose();
  client.dispose();
});

function replyUsage(
  socket: { sent: string[]; simulateMessage: (data: string) => void },
  usage: readonly (typeof SAMPLE_ACCOUNT_USAGE_CLAUDE)[],
): void {
  const request = JSON.parse(socket.sent[socket.sent.length - 1]!) as {
    id: number;
  };
  socket.simulateMessage(
    JSON.stringify({
      type: "response",
      id: request.id,
      outcome: {
        status: "success",
        output: { type: "account_usage", usage: [...usage] },
      },
    }),
  );
}
