import { expect, test } from "nsh/test";
import { SAMPLE_PROVIDERS } from "../features/settings/sample-models";
import {
  SAMPLE_ACCOUNT_USAGE_CLAUDE,
  SAMPLE_ACCOUNT_USAGE_STALE,
  SAMPLE_ACCOUNT_USAGE_UNKNOWN,
  SAMPLE_ACCOUNT_USAGE_WARN,
  USAGE_NOW_MS,
} from "./usage-sample";
import {
  highestKnownPercent,
  usageAsOf,
  usageBarPercent,
  usageButtonLabel,
  usageButtonVisible,
  usageMeterLabel,
  usageMeterText,
  usageMeterWarns,
  usageProviderBlocks,
  usageResetCopy,
  usageUnavailableLine,
  formatTokenAmount,
} from "./usage-format";
import { keptOutLine, keptOutWindowWord } from "./top-bar-usage";

const FIVE_HOUR = SAMPLE_ACCOUNT_USAGE_CLAUDE.pools[0]!.meters[0]!;
const WEEKLY = SAMPLE_ACCOUNT_USAGE_CLAUDE.pools[0]!.meters[1]!;
const OPUS_POOL = SAMPLE_ACCOUNT_USAGE_CLAUDE.pools[1]!;
const OPUS = OPUS_POOL.meters[0]!;
const EXTRA = SAMPLE_ACCOUNT_USAGE_CLAUDE.pools[2]!;

test("unknown percent is never shown as 0%", () => {
  expect(usageMeterText(OPUS, USAGE_NOW_MS)).toContain("unknown");
  expect(usageMeterText(OPUS, USAGE_NOW_MS)).not.toContain("0%");
  expect(usageBarPercent(undefined)).toBe(0);
  expect(highestKnownPercent([SAMPLE_ACCOUNT_USAGE_UNKNOWN])).toBe(null);
  expect(usageButtonLabel(null)).toBe("Usage");
});

test("highest known percent and reset wording", () => {
  expect(highestKnownPercent([SAMPLE_ACCOUNT_USAGE_CLAUDE])).toBe(72);
  expect(usageButtonLabel(72)).toBe("Usage 72%");
  expect(usageMeterText(FIVE_HOUR, USAGE_NOW_MS)).toBe(
    "72% · resets in 2 h 10 min",
  );
  expect(usageResetCopy(WEEKLY.resets_at, USAGE_NOW_MS)).toMatch(
    /^resets (Sun|Mon|Tue|Wed|Thu|Fri|Sat) \d{2}:\d{2}$/,
  );
});

test("per-model label, unavailable line, warn, stale footer", () => {
  expect(usageMeterLabel(OPUS_POOL, OPUS)).toBe("Weekly · Opus");
  expect(usageUnavailableLine(EXTRA)).toBe(
    "Extra usage · Disabled by your organization",
  );
  expect(usageMeterWarns(SAMPLE_ACCOUNT_USAGE_WARN.pools[0]!.meters[0]!)).toBe(
    true,
  );
  expect(usageMeterWarns(FIVE_HOUR)).toBe(false);
  expect(usageAsOf(SAMPLE_ACCOUNT_USAGE_STALE.observed_at, USAGE_NOW_MS)).toMatch(
    /^as of \d{2}:\d{2}$/,
  );
  expect(usageAsOf(SAMPLE_ACCOUNT_USAGE_CLAUDE.observed_at, USAGE_NOW_MS)).toBe(
    null,
  );
});

test("button visibility and provider blocks", () => {
  expect(usageButtonVisible([], [])).toBe(false);
  expect(usageButtonVisible([], SAMPLE_PROVIDERS)).toBe(true);
  const blocks = usageProviderBlocks(
    [SAMPLE_ACCOUNT_USAGE_CLAUDE],
    SAMPLE_PROVIDERS,
    USAGE_NOW_MS,
  );
  expect(blocks.map((block) => block.provider)).toEqual(["claude", "cursor"]);
  expect(blocks[1]!.empty).toBe("No usage reading yet");
  expect(usageBarPercent(140)).toBe(100);
});

test("formatTokenAmount covers the compact token table", () => {
  expect(formatTokenAmount(0)).toBe("0 tokens");
  expect(formatTokenAmount(999)).toBe("999 tokens");
  expect(formatTokenAmount(12_400)).toBe("12.4k tokens");
  expect(formatTokenAmount(1_100_000)).toBe("1.1M tokens");
  expect(formatTokenAmount(6_400_000)).toBe("6.4M tokens");
});

test("usage popover hides the test-only fake provider", () => {
  const fake = {
    id: "fake",
    display_name: "Fake agent (testing)",
    supports_mcp: true,
    availability: "available" as const,
  };
  const blocks = usageProviderBlocks(
    [SAMPLE_ACCOUNT_USAGE_CLAUDE],
    [...SAMPLE_PROVIDERS, fake],
    USAGE_NOW_MS,
  );
  expect(blocks.map((block) => block.provider)).toEqual(["claude", "cursor"]);
  expect(blocks.some((block) => block.name.includes("Fake"))).toBe(false);
});

test("kept-out line uses window word, size and token estimate", () => {
  expect(keptOutWindowWord("last7_days")).toBe("last 7 days");
  expect(
    keptOutLine(12_582_912, 1_048_576, "last 7 days", (bytes) => `${bytes} B`),
  ).toBe("Kept out of context last 7 days: 11534336 B (≈ 2.9M tokens)");
});

const CURSOR_SNAPSHOT = { ...SAMPLE_ACCOUNT_USAGE_CLAUDE, provider: "cursor" };

test("only connected providers are listed when readiness is known", () => {
  const ready = (id: string) => id === "claude";
  const blocks = usageProviderBlocks(
    [SAMPLE_ACCOUNT_USAGE_CLAUDE, CURSOR_SNAPSHOT],
    SAMPLE_PROVIDERS,
    USAGE_NOW_MS,
    ready,
  );
  expect(blocks.map((block) => block.provider)).toEqual(["claude"]);
  expect(usageButtonVisible([], SAMPLE_PROVIDERS, () => false)).toBe(false);
  expect(usageButtonVisible([CURSOR_SNAPSHOT], SAMPLE_PROVIDERS, () => false)).toBe(
    false,
  );
  expect(usageButtonVisible([], SAMPLE_PROVIDERS, ready)).toBe(true);
  expect(
    usageProviderBlocks([], SAMPLE_PROVIDERS, USAGE_NOW_MS, () => false),
  ).toEqual([]);
});

test("a reset time already passed is not shown as a countdown", () => {
  expect(usageResetCopy(USAGE_NOW_MS - 3_600_000, USAGE_NOW_MS)).toBe(
    "reset passed",
  );
  expect(usageResetCopy(USAGE_NOW_MS, USAGE_NOW_MS)).toBe("reset passed");
  expect(usageResetCopy(USAGE_NOW_MS + 90 * 60_000, USAGE_NOW_MS)).toBe(
    "resets in 1 h 30 min",
  );
  expect(usageAsOf(USAGE_NOW_MS - 30 * 3_600_000, USAGE_NOW_MS)).toMatch(
    /^as of (Sun|Mon|Tue|Wed|Thu|Fri|Sat) \d{2}:\d{2}$/,
  );
});
