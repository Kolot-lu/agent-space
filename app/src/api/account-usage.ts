import type { AccountUsageDto } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Latest account-usage snapshots (`list_account_usage`), sorted by provider id.
 */
export async function listAccountUsage(
  client: DaemonClient,
): Promise<AccountUsageDto[]> {
  const outcome = await client.request({ type: "list_account_usage" });
  return expectOutput(outcome, "account_usage", "list_account_usage").usage;
}

/**
 * Asks the daemon to re-read usage from every signed-in provider in the background
 * (`refresh_account_usage`). Returns at once; fresher readings arrive as `account_usage_changed`.
 */
export async function refreshAccountUsage(client: DaemonClient): Promise<void> {
  const outcome = await client.request({ type: "refresh_account_usage" });
  expectOutput(outcome, "done", "refresh_account_usage");
}
