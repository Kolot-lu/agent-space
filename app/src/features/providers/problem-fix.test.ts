import { expect, test } from "nsh/test";
import { problemPlan } from "./problem-fix";

test("each fix kind has its own title and primary action, for any provider", () => {
  for (const name of ["Claude Code", "Cursor Agent"]) {
    expect(problemPlan("sign_in", name, [])).toEqual({
      title: "Sign-in expired",
      step: "sign_in",
      label: "Sign in again",
    });
    expect(problemPlan("reinstall", name, []).step).toBe("reinstall");
    expect(problemPlan("install_copy", name, []).label).toBe("Install a KAS copy");
    expect(problemPlan("install_failed", name, [])).toEqual({
      title: "Install failed",
      step: "install",
      label: "Try again",
    });
    expect(problemPlan("other", name, [])).toEqual({
      title: `${name} needs attention`,
      step: null,
      label: "",
    });
  }
});

test("use_found names the copy to use, and falls back to a KAS copy without one", () => {
  expect(problemPlan("use_found", "Claude Code", ["/usr/local/bin/claude"])).toEqual({
    title: "Program problem",
    step: "use",
    label: "Use /usr/local/bin/claude",
  });
  expect(problemPlan("use_found", "Claude Code", []).label).toBe("Install a KAS copy");
});

test("a problem from an older daemon with no fix kind makes no guess", () => {
  expect(problemPlan(undefined, "Cursor Agent", []).step).toBeNull();
});
