import { expect, test } from "nsh/test";
import { STATS_HINT, STATS_PROVIDERS, STATS_ROWS } from "./stats-fixtures";
import {
  FIRST_PASS_WARN_PERCENT,
  activeCellLabel,
  firstPassWarns,
  hintBannerCopy,
  sortStatsRows,
  unattributedFootnote,
} from "./stats-copy";

test("first-pass threshold is named once", () => {
  expect(FIRST_PASS_WARN_PERCENT).toBe(75);
  expect(firstPassWarns(74.9)).toBe(true);
  expect(firstPassWarns(75)).toBe(false);
});

test("active cell formats buckets and marks estimates", () => {
  expect(activeCellLabel(STATS_ROWS[0]!)).toBe("31m / 1h 20m / 3h 05m");
  expect(activeCellLabel(STATS_ROWS[5]!)).toBe("≈ 20m / — / —");
});

test("hint copy uses display names and token percents", () => {
  expect(hintBannerCopy(STATS_HINT, STATS_PROVIDERS)).toBe(
    "Cursor Agent (gpt-5) uses 50% fewer tokens per task for frontend with similar first-pass accept (76% vs 78%).",
  );
});

test("unattributed footnote is omitted at zero", () => {
  expect(unattributedFootnote(0)).toBe("");
  expect(unattributedFootnote(2)).toBe(
    "2 finished tasks without token data are not shown.",
  );
});

test("sort by tokens ascending puts the lowest tokens first", () => {
  const sorted = sortStatsRows(
    STATS_ROWS,
    { key: "tokens", dir: 1 },
    STATS_PROVIDERS,
  );
  expect(sorted[0]?.model).toBe("haiku");
  expect(sorted[sorted.length - 1]?.model).toBe("opus");
});
