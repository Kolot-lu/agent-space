import { describe, expect, test } from "nsh/test";
import type { ToolCheck } from "../../generated";
import { gitRowState } from "./git-row-state";

const tool = (installed: boolean): ToolCheck =>
  ({ name: "git", installed, version: installed ? "2.45.0" : null }) as ToolCheck;

describe("gitRowState", () => {
  test("no answer while checking is checking, not missing", () => {
    expect(gitRowState(null, true)).toBe("checking");
  });
  test("no answer after the check ended is unknown", () => {
    expect(gitRowState(null, false)).toBe("unknown");
  });
  test("a real answer wins over the checking flag", () => {
    expect(gitRowState(tool(true), true)).toBe("found");
    expect(gitRowState(tool(false), false)).toBe("missing");
  });
});
