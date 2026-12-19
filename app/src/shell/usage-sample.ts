import type { AccountUsageDto } from "../generated";

/** Fixed clock for usage copy tests and harness screenshots. */
export const USAGE_NOW_MS = Date.UTC(2026, 11, 19, 14, 0);

const FIVE_HOUR_RESET = USAGE_NOW_MS + (2 * 60 + 10) * 60_000;
const WEEKLY_RESET = new Date(2026, 11, 21, 9, 0).getTime();

/**
 * Claude snapshot matching the review screenshots: 5-hour, weekly, Opus
 * unknown, extra usage unavailable.
 */
export const SAMPLE_ACCOUNT_USAGE_CLAUDE: AccountUsageDto = {
  provider: "claude",
  source: "acp_quota",
  observed_at: USAGE_NOW_MS - 2 * 60_000,
  pools: [
    {
      id: "plan",
      label: "Plan usage",
      state: "available",
      meters: [
        {
          id: "five_hour",
          label: "5-hour limit",
          kind: "window_5h",
          window: "PT5H",
          used_percent: 72,
          resets_at: FIVE_HOUR_RESET,
          status: "ok",
        },
        {
          id: "seven_day",
          label: "Weekly limit",
          kind: "weekly",
          window: "P7D",
          used_percent: 41,
          resets_at: WEEKLY_RESET,
          status: "ok",
        },
      ],
    },
    {
      id: "seven_day_opus",
      label: "Opus weekly",
      state: "available",
      scope: "opus",
      meters: [
        {
          id: "seven_day",
          label: "Weekly limit",
          kind: "weekly",
          window: "P7D",
          resets_at: WEEKLY_RESET,
          status: "unknown",
        },
      ],
    },
    {
      id: "extra_usage",
      label: "Extra usage",
      state: "unavailable",
      description: "Disabled by your organization",
      meters: [],
    },
  ],
};

/** Same Claude windows with the 5-hour meter in the warn band. */
export const SAMPLE_ACCOUNT_USAGE_WARN: AccountUsageDto = {
  ...SAMPLE_ACCOUNT_USAGE_CLAUDE,
  pools: SAMPLE_ACCOUNT_USAGE_CLAUDE.pools.map((pool) => {
    if (pool.id !== "plan") {
      return pool;
    }
    return {
      ...pool,
      meters: pool.meters.map((meter) =>
        meter.id === "five_hour"
          ? { ...meter, used_percent: 84, status: "warning" as const }
          : meter,
      ),
    };
  }),
};

/** Snapshot with no known percents, for the button without a number. */
export const SAMPLE_ACCOUNT_USAGE_UNKNOWN: AccountUsageDto = {
  provider: "claude",
  source: "acp_quota",
  observed_at: USAGE_NOW_MS,
  pools: [
    {
      id: "plan",
      label: "Plan usage",
      state: "available",
      meters: [
        {
          id: "five_hour",
          label: "5-hour limit",
          kind: "window_5h",
          window: "PT5H",
          resets_at: FIVE_HOUR_RESET,
          status: "unknown",
        },
      ],
    },
  ],
};

/** Stale snapshot for the `as of` footer. */
export const SAMPLE_ACCOUNT_USAGE_STALE: AccountUsageDto = {
  ...SAMPLE_ACCOUNT_USAGE_CLAUDE,
  observed_at: USAGE_NOW_MS - 15 * 60_000,
};
