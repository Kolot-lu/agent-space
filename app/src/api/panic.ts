import type { CommandOutput } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type PanicPreview = Extract<CommandOutput, { type: "panic_preview" }>;
export type PanicReport = Extract<CommandOutput, { type: "panic_report" }>;

/**
 * Counts for the Panic confirm dialog (`get_panic_preview`).
 */
export async function getPanicPreview(
  client: DaemonClient,
): Promise<PanicPreview> {
  const outcome = await client.request({ type: "get_panic_preview" });
  return expectOutput(outcome, "panic_preview", "get_panic_preview");
}

/**
 * Pause all pausable agents, then stop agent-owned commands (`panic`).
 */
export async function panic(client: DaemonClient): Promise<PanicReport> {
  const outcome = await client.request({ type: "panic" });
  return expectOutput(outcome, "panic_report", "panic");
}
