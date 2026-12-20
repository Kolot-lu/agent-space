import { mountFeedHarness } from "./feed-harness-mount";

export type FeedShotMode = "feed" | "stopped" | "empty";

/**
 * Screenshot harness: Feed with reports, stopped banner, or empty.
 */
export function mountFeedShot(mode: FeedShotMode): void {
  mountFeedHarness({
    empty: mode === "empty",
    stopped: mode === "stopped",
    tools: false,
  });
}
