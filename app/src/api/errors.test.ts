import { expect, test } from "nsh/test";
import { DaemonError, errorMessage } from "./errors";

test("errorMessage returns Error message", () => {
  expect(errorMessage(new Error("daemon down"))).toBe("daemon down");
});

test("errorMessage returns DaemonError message", () => {
  expect(
    errorMessage(new DaemonError("not_reachable", "cannot connect")),
  ).toBe("cannot connect");
});

test("errorMessage stringifies non-Error values", () => {
  expect(errorMessage("plain")).toBe("plain");
  expect(errorMessage(42)).toBe("42");
});