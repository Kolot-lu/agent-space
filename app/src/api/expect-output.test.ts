import { expect, test } from "nsh/test";
import type { Outcome } from "../generated";
import { DaemonError } from "./errors";
import { expectDaemonError } from "./fake-client";
import { expectOutput } from "./expect-output";

test("expectOutput returns the matching success payload", () => {
  const outcome: Outcome = {
    status: "success",
    output: {
      type: "messages",
      messages: [],
    },
  };
  const output = expectOutput(outcome, "messages", "list_messages");
  expect(output.type).toBe("messages");
  expect(output.messages).toEqual([]);
});

test("expectOutput throws DaemonError on failure", () => {
  const outcome: Outcome = {
    status: "failure",
    error: { code: "not_found", message: "missing" },
  };
  expect(() => expectOutput(outcome, "messages", "list_messages")).toThrow(
    DaemonError,
  );
});

test("expectOutput throws on unexpected output type", () => {
  const outcome: Outcome = {
    status: "success",
    output: { type: "done" },
  };
  expect(() => expectOutput(outcome, "messages", "list_messages")).toThrow(
    DaemonError,
  );
  try {
    expectOutput(outcome, "messages", "list_messages");
    expect(false).toBe(true);
  } catch (err) {
    expectDaemonError(err, "list_messages", "contains");
    expectDaemonError(err, "done", "contains");
  }
});
