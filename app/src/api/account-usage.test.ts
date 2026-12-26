import { expect, test } from "nsh/test";
import { SAMPLE_ACCOUNT_USAGE_CLAUDE } from "../shell/usage-sample";
import { listAccountUsage, refreshAccountUsage } from "./account-usage";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";

test("listAccountUsage sends list_account_usage and returns usage", async () => {
  const { client, socket } = await openedClient();
  const pending = listAccountUsage(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: {
      type: "account_usage",
      usage: [SAMPLE_ACCOUNT_USAGE_CLAUDE],
    },
  });
  expect(command).toEqual({ type: "list_account_usage" });
  await expect(pending).resolves.toEqual([SAMPLE_ACCOUNT_USAGE_CLAUDE]);
  client.dispose();
});

test("listAccountUsage surfaces daemon failure messages", async () => {
  const { client, socket } = await openedClient();
  const pending = listAccountUsage(client);
  await expectDaemonFailure(socket, pending, "usage store unavailable");
  client.dispose();
});

test("refreshAccountUsage sends refresh_account_usage and expects done", async () => {
  const { client, socket } = await openedClient();
  const pending = refreshAccountUsage(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "done" },
  });
  expect(command).toEqual({ type: "refresh_account_usage" });
  await pending;
  client.dispose();
});
