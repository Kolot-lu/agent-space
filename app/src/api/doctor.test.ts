import { expect, test } from "nsh/test";
import { getDoctorReport } from "./doctor";
import { exchange, openedClient } from "./fake-client";

test("getDoctorReport unwraps the doctor report", async () => {
  const { client, socket } = await openedClient();
  const report = {
    providers: [
      {
        provider: "claude",
        installed: true,
        logged_in: true,
        problems: [],
      },
    ],
    tools: [{ name: "git", installed: true }],
  };
  const pending = getDoctorReport(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "doctor", report },
  });
  expect(command).toEqual({ type: "doctor" });
  await expect(pending).resolves.toEqual(report);
  client.dispose();
});
