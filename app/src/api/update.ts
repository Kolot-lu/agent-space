import type { Event, UpdateSettings, UpdateStatus } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Current update state of the daemon behind `client` (`get_update_status`). */
export async function getUpdateStatus(client: DaemonClient): Promise<UpdateStatus> {
  const outcome = await client.request({ type: "get_update_status" });
  return expectOutput(outcome, "update_status", "get_update_status").status;
}

/** Asks the daemon to look for a release now (`check_for_update`). */
export async function checkForUpdate(client: DaemonClient): Promise<UpdateStatus> {
  const outcome = await client.request({ type: "check_for_update" });
  return expectOutput(outcome, "update_status", "check_for_update").status;
}

/**
 * Starts installing `version` (`apply_update`). `force` stops running agents
 * instead of waiting for them to finish.
 */
export async function applyUpdate(
  client: DaemonClient,
  version: string,
  force = false,
): Promise<UpdateStatus> {
  const outcome = await client.request({ type: "apply_update", version, force });
  return expectOutput(outcome, "update_status", "apply_update").status;
}

/** Leaves the draining phase and goes back to ready (`cancel_update`). */
export async function cancelUpdate(client: DaemonClient): Promise<UpdateStatus> {
  const outcome = await client.request({ type: "cancel_update" });
  return expectOutput(outcome, "update_status", "cancel_update").status;
}

/** Saves the check / install-mode settings (`set_update_settings`). */
export async function setUpdateSettings(
  client: DaemonClient,
  settings: UpdateSettings,
): Promise<UpdateSettings> {
  const outcome = await client.request({ type: "set_update_settings", settings });
  return expectOutput(outcome, "update_settings", "set_update_settings").settings;
}

/** Calls `handler` for every `UpdateStateChanged` event; returns the unsubscribe. */
export function onUpdateStateChanged(
  client: DaemonClient,
  handler: (status: UpdateStatus) => void,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "update_state_changed") {
      const { type: _type, ...status } = event;
      handler(status);
    }
  });
}
