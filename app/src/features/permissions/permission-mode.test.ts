import { expect, test } from "nsh/test";
import type { PermissionMode } from "../../generated";
import {
  DEFAULT_PERMISSION_MODE,
  PERMISSION_MODE_OPTIONS,
  permissionModeHint,
  permissionModeLabel,
} from "./permission-mode";

const ALL_MODES: readonly PermissionMode[] = [
  "manual",
  "accept_edits",
  "auto",
];

test("PERMISSION_MODE_OPTIONS lists every mode in Ask me → Full auto order", () => {
  expect(PERMISSION_MODE_OPTIONS.map((o) => o.value)).toEqual([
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
