import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import { getPanicPreview, panic } from "./panic";

test("getPanicPreview and panic round-trip on the fake client", async () => {
  const { client, socket } = await openedClient();

  const previewPending = getPanicPreview(client);
  expect(
    await exchange(socket, previewPending, {
      status: "success",
      output: {
        type: "panic_preview",
        running_commands: 3,
        queued_commands: 2,
        agents: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
        projects: ["11111111-1111-4111-8111-111111111111"],
      },
    }),
  ).toEqual({ type: "get_panic_preview" });
  await expect(previewPending).resolves.toEqual({
    type: "panic_preview",
    running_commands: 3,
    queued_commands: 2,
    agents: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
    projects: ["11111111-1111-4111-8111-111111111111"],
  });

  const panicPending = panic(client);
  expect(
    await exchange(socket, panicPending, {
      status: "success",
      output: {
        type: "panic_report",
        killed_commands: 3,
        cancelled_commands: 2,
        paused_agents: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
        projects: ["11111111-1111-4111-8111-111111111111"],
        failures: [],
      },
    }),
  ).toEqual({ type: "panic" });
  await expect(panicPending).resolves.toEqual({
    type: "panic_report",
    killed_commands: 3,
    cancelled_commands: 2,
    paused_agents: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
    projects: ["11111111-1111-4111-8111-111111111111"],
    failures: [],
  });

  client.dispose();
});
