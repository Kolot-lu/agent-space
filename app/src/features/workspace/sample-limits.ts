import type { LimitState } from "../../generated";
import { SAMPLE_AGENTS } from "./sample-agents";

/** Claude 5-hour window fixture (api / session tests). */
export const SAMPLE_LIMIT_CLAUDE_WINDOW: LimitState = {
  provider: "claude",
  provider_name: "Claude",
  kind: "window_5h",
  resets_at: Date.UTC(2026, 0, 1, 15, 0),
  next_check_at: Date.UTC(2026, 0, 1, 15, 0, 30),
  agents: [SAMPLE_AGENTS[2]!.id],
};

/** Cursor rate-limit fixture. */
export const SAMPLE_LIMIT_CURSOR_RATE: LimitState = {
  provider: "cursor",
  provider_name: "Cursor",
  kind: "rate_limit",
  next_check_at: Date.UTC(2026, 0, 1, 14, 20),
  agents: [SAMPLE_AGENTS[0]!.id],
};
