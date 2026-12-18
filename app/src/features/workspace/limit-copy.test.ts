import { expect, test } from "nsh/test";
import type { LimitState } from "../../generated";
import {
  formatLimitClock,
  formatLimitRemaining,
  limitBannerBody,
  limitBannerTitle,
  limitBannerWhen,
  limitChipLabel,
  limitChipTooltip,
  limitForAgent,
  limitKindWords,
  limitPillDetail,
  limitPillLabel,
  limitSidebarHint,
  limitTranscriptText,
} from "./limit-copy";

const RESET = Date.UTC(2026, 5, 18, 15, 0);
const CHECK = Date.UTC(2026, 5, 18, 14, 20);
const NOW = Date.UTC(2026, 5, 18, 14, 22);

const KNOWN: LimitState = {
  provider: "claude",
  provider_name: "Claude",
  kind: "window_5h",
  resets_at: RESET,
  next_check_at: RESET + 30_000,
  agents: ["cccccccc-cccc-4ccc-8ccc-cccccccccccc"],
};

const UNKNOWN: LimitState = {
  provider: "cursor",
  provider_name: "Cursor",
  kind: "rate_limit",
  next_check_at: CHECK,
  agents: ["aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"],
};

test("limitKindWords covers every wire kind", () => {
  expect(limitKindWords("window_5h")).toBe("5-hour window");
  expect(limitKindWords("weekly")).toBe("weekly limit");
  expect(limitKindWords("rate_limit")).toBe("rate limit");
  expect(limitKindWords("unknown")).toBe("usage limit");
  expect(limitKindWords("other")).toBe("usage limit");
});

test("formatLimitRemaining uses min and h min forms", () => {
  expect(formatLimitRemaining(NOW + 38 * 60_000, NOW)).toBe("38 min");
  expect(formatLimitRemaining(NOW + 60 * 60_000, NOW)).toBe("1 h");
  expect(formatLimitRemaining(NOW + 90 * 60_000, NOW)).toBe("1 h 30 min");
  expect(formatLimitRemaining(NOW - 1_000, NOW)).toBe("1 min");
});

test("pill and banner copy for known and unknown resets", () => {
  expect(limitPillLabel(KNOWN)).toContain("resumes");
  expect(limitPillLabel(KNOWN)).toContain(formatLimitClock(RESET));
  expect(limitPillLabel(UNKNOWN)).toContain("checking again");
  expect(limitPillLabel(UNKNOWN)).toContain(formatLimitClock(CHECK));
  expect(limitPillDetail(KNOWN, NOW)).toContain("5-hour window");
  expect(limitBannerTitle("backend", KNOWN)).toBe(
    "backend is waiting for the Claude limit",
  );
  expect(limitBannerWhen(KNOWN, NOW)).toMatch(/resumes at .* \(in 38 min\)/);
  expect(limitBannerWhen(UNKNOWN, NOW)).toMatch(/checking again at /);
  expect(limitBannerBody(KNOWN)).toContain(
    "The agent keeps its context and continues automatically.",
  );
  expect(limitBannerBody(KNOWN)).not.toContain("personal");
});

test("chip and sidebar and transcript copy", () => {
  expect(limitChipLabel(KNOWN)).toContain("limited until");
  expect(limitChipLabel(UNKNOWN)).toBe("Cursor limited");
  expect(limitChipTooltip(KNOWN, NOW)).toContain("5-hour window");
  expect(limitSidebarHint({ type: "waiting_limit", provider: "claude" })).toBe(
    "waiting for limit",
  );
  expect(
    limitSidebarHint({
      type: "waiting_limit",
      provider: "claude",
      resets_at: RESET,
    }),
  ).toBe(`waiting for limit until ${formatLimitClock(RESET)}`);
  expect(
    limitTranscriptText({
      providerName: "Claude",
      kind: "window_5h",
      resetsAt: RESET,
    }),
  ).toContain("Resumes at");
  expect(
    limitTranscriptText({ providerName: "Claude", kind: "weekly" }),
  ).toContain("Waiting for the reset.");
});

test("limitForAgent prefers agents list then provider", () => {
  expect(
    limitForAgent(
      [KNOWN, UNKNOWN],
      "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
      { type: "waiting_limit", provider: "claude" },
    ),
  ).toEqual(KNOWN);
  expect(
    limitForAgent([UNKNOWN], "missing", {
      type: "waiting_limit",
      provider: "cursor",
    }),
  ).toEqual(UNKNOWN);
  expect(limitForAgent([KNOWN], "missing", { type: "running" })).toBe(null);
});
