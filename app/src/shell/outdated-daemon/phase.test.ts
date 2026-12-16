import { expect, test } from "nsh/test";
import {
  beginRestartPhase,
  phaseFromEnsureResult,
  restartFailedPhase,
  restartSucceededPhase,
  showsOutdatedBanner,
} from "./phase";

test("outdated_busy becomes outdated_waiting and shows the banner", () => {
  const phase = phaseFromEnsureResult({ kind: "outdated_busy" });
  expect(phase).toEqual({ kind: "outdated_waiting" });
  expect(showsOutdatedBanner(phase)).toBe(true);
});

test("already_running / spawned / restarted clear the banner", () => {
  expect(phaseFromEnsureResult({ kind: "already_running" })).toEqual({
    kind: "up_to_date",
  });
  expect(phaseFromEnsureResult({ kind: "spawned", pid: 1 })).toEqual({
    kind: "up_to_date",
  });
  expect(phaseFromEnsureResult({ kind: "restarted", pid: 2 })).toEqual({
    kind: "up_to_date",
  });
  expect(showsOutdatedBanner({ kind: "up_to_date" })).toBe(false);
});

test("failed keeps the banner with a message", () => {
  const phase = restartFailedPhase("port still held");
  expect(phase).toEqual({ kind: "failed", message: "port still held" });
  expect(showsOutdatedBanner(phase)).toBe(true);
  expect(showsOutdatedBanner(beginRestartPhase())).toBe(true);
  expect(restartSucceededPhase()).toEqual({ kind: "up_to_date" });
});
