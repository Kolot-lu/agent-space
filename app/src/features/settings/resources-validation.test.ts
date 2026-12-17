import { expect, test } from "nsh/test";
import type { CommandLimits } from "../../generated";
import {
  draftFromLimits,
  limitsFromResourcesDraft,
  resourcesDraftValid,
  validateResourcesDraft,
} from "./resources-validation";

const LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask",
};

test("rejects warn ≥ act and out-of-range percents", () => {
  expect(
    validateResourcesDraft({
      heavyCap: 2,
      policy: "ask",
      warnAt: 95,
      actAt: 95,
    }),
  ).toEqual({
    warnAt: "Warn at must be below Act at.",
    actAt: "Act at must be above Warn at.",
  });
  expect(
    resourcesDraftValid({
      heavyCap: 2,
      policy: "ask",
      warnAt: 85,
      actAt: 95,
    }),
  ).toBe(true);
  expect(
    validateResourcesDraft({
      heavyCap: 2,
      policy: "ask",
      warnAt: 40,
      actAt: 95,
    }).warnAt,
  ).toContain("between");
});

test("maps draft to limits and back", () => {
  const draft = draftFromLimits(LIMITS);
  expect(draft).toEqual({
    heavyCap: 2,
    policy: "ask",
    warnAt: 85,
    actAt: 95,
  });
  expect(
    limitsFromResourcesDraft(
      { heavyCap: 3, policy: "auto", warnAt: 80, actAt: 92 },
      LIMITS,
    ),
  ).toEqual({
    heavy_cap: 3,
    min_ram_available_percent: 20,
    max_cpu_percent: 90,
    act_ram_percent: 92,
    memory_policy: "auto",
  });
});
