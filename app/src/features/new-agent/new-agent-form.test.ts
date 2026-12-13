import { expect, test } from "nsh/test";
import {
  hasNewAgentFieldErrors,
  toNewAgent,
  validateNewAgent,
} from "./new-agent-form";

const EXISTING = ["frontend", "Coordinator"] as const;

test("validateNewAgent requires a name", () => {
  const actual = validateNewAgent({ name: "  ", role: "backend" }, EXISTING);
  expect(actual.name).toBe("Name is required.");
  expect(actual.role).toBe(undefined);
});

test("validateNewAgent rejects a duplicate name ignoring case", () => {
  const actual = validateNewAgent({ name: "FrontEnd", role: "backend" }, EXISTING);
  expect(actual.name).toBe("An agent with this name already exists.");
});

test("validateNewAgent requires a role", () => {
  const actual = validateNewAgent({ name: "qa", role: "" }, EXISTING);
  expect(actual.role).toBe("Role is required.");
  expect(actual.name).toBe(undefined);
});

test("validateNewAgent rejects a role that is not a daemon slug", () => {
  expect(validateNewAgent({ name: "qa", role: "Backend" }, EXISTING).role).toBeTruthy();
  expect(validateNewAgent({ name: "qa", role: "-bad" }, EXISTING).role).toBeTruthy();
  expect(validateNewAgent({ name: "qa", role: "has space" }, EXISTING).role).toBeTruthy();
  expect(validateNewAgent({ name: "qa", role: "a".repeat(33) }, EXISTING).role).toBeTruthy();
});

test("validateNewAgent accepts a unique name and a valid role slug", () => {
  const actual = validateNewAgent({ name: "qa-1", role: "ui-lead" }, EXISTING);
  expect(actual).toEqual({ name: undefined, role: undefined });
  expect(hasNewAgentFieldErrors(actual)).toBe(false);
});

test("hasNewAgentFieldErrors is true when any field failed", () => {
  expect(hasNewAgentFieldErrors({ name: "Name is required." })).toBe(true);
  expect(hasNewAgentFieldErrors({ role: "Role is required." })).toBe(true);
  expect(hasNewAgentFieldErrors({})).toBe(false);
});

test("toNewAgent builds a worker payload", () => {
  const actual = toNewAgent({
    name: "  qa  ",
    role: " backend ",
    model: { provider: "claude", model: "sonnet", reasoning_effort: "low" },
    permissionMode: "accept_edits",
  });
  expect(actual).toEqual({
    name: "qa",
    role: "backend",
    kind: "worker",
    model: { provider: "claude", model: "sonnet", reasoning_effort: "low" },
    permission_mode: "accept_edits",
  });
});
