import { expect, test } from "nsh/test";
import type { PermissionMode } from "../../generated";
import {
  DEFAULT_PERMISSION_MODE,
  permissionModeHint,
  permissionModeLabel,
  permissionModeOptions,
} from "./permission-mode";

const ALL_MODES: readonly PermissionMode[] = [
  "manual",
  "accept_edits",
  "auto",
];

test("permissionModeOptions lists every mode in Ask me → Full auto order", () => {
  expect(permissionModeOptions().map((o) => o.value)).toEqual([
    "manual",
    "accept_edits",
    "auto",
  ]);
  expect(DEFAULT_PERMISSION_MODE).toBe("manual");
});

test("permissionModeLabel covers every PermissionMode", () => {
  for (const mode of ALL_MODES) {
    expect(permissionModeLabel(mode).length).toBeGreaterThan(0);
  }
  expect(permissionModeLabel("manual")).toBe("Ask me");
  expect(permissionModeLabel("accept_edits")).toBe("Auto-accept edits");
  expect(permissionModeLabel("auto")).toBe("Full auto");
});

test("permissionModeHint covers every PermissionMode", () => {
  for (const mode of ALL_MODES) {
    expect(permissionModeHint(mode).length).toBeGreaterThan(0);
  }
});

test("Ask me on a Cursor agent says it only reads; other providers keep their text", () => {
  const manual = (provider: string): string => permissionModeOptions(provider)[0]!.hint;
  expect(manual("cursor")).toContain("changes no files");
  expect(manual("claude")).toBe("Every tool call waits for your answer in Needs you");
  expect(manual("opencode")).toBe(manual("claude"));
  expect(permissionModeHint("accept_edits", "cursor")).toBe(permissionModeHint("accept_edits"));
});
