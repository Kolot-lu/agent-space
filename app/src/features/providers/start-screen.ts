import type { ProviderSetupStatus } from "../../generated";
import { providersAllowContinue } from "./card-state";

export type StartScreen = "pending" | "welcome" | "projects";

export type StartInputs = {
  /** The welcome screen was shown and left before; null while unknown. */
  readonly welcomeSeen: boolean | null;
  /** Provider statuses, null until a load answered. */
  readonly statuses: readonly ProviderSetupStatus[] | null;
  readonly loading: boolean;
  /** The daemon could not be reached; the welcome screen explains it. */
  readonly unreachable: boolean;
};

/**
 * Which screen the app opens on. The welcome screen is for the first launch on
 * a device and for when no provider is connected; otherwise Projects. While the
 * answer is still loading nothing is decided, so the welcome screen never flashes.
 */
export function resolveStartScreen(input: StartInputs): StartScreen {
  if (input.unreachable) {
    return "welcome";
  }
  if (input.welcomeSeen == null || (input.loading && input.statuses == null)) {
    return "pending";
  }
  if (input.statuses == null) {
    return "welcome";
  }
  if (!input.welcomeSeen || !providersAllowContinue(input.statuses)) {
    return "welcome";
  }
  return "projects";
}
