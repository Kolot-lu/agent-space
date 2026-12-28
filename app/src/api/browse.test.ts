import { expect, test } from "nsh/test";
import { createDir } from "./browse";
import type { DaemonClient } from "./client";
import { DaemonError } from "./errors";

test("a device that never answers is said to need an update", async () => {
  const silent = {
    request: () => Promise.reject(new DaemonError("request_timeout", "request 1 timed out")),
  } as unknown as DaemonClient;

  const failed = await createDir(silent, "/home/deploy", "billing").then(
    () => "",
    (error: unknown) => (error as Error).message,
  );

  expect(failed).toContain("older version of KAS");
});
