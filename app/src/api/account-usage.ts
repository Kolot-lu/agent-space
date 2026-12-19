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
