import type {
  CleanupOutcome,
  CleanupRequest,
  ProjectId,
  StorageReport,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Cached accounting snapshot for a project (`get_storage`).
 */
export async function getStorage(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<StorageReport> {
  const outcome = await client.request({
    type: "get_storage",
    project_id: projectId,
  });
  return expectOutput(outcome, "storage", "get_storage").report;
}

/**
 * Starts a fresh zone scan (`rescan_storage`).
 */
export async function rescanStorage(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<StorageReport> {
  const outcome = await client.request({
    type: "rescan_storage",
    project_id: projectId,
  });
  return expectOutput(outcome, "storage", "rescan_storage").report;
}

/**
 * Clears an agent's removal request (`dismiss_storage_request`).
 */
export async function dismissStorageRequest(
  client: DaemonClient,
  projectId: ProjectId,
  itemId: string,
): Promise<StorageReport> {
  const outcome = await client.request({
    type: "dismiss_storage_request",
    project_id: projectId,
    item_id: itemId,
  });
  return expectOutput(outcome, "storage", "dismiss_storage_request").report;
}

/**
 * Removes storage items (`cleanup_storage`).
 */
export async function cleanupStorage(
  client: DaemonClient,
  projectId: ProjectId,
  request: CleanupRequest,
  confirmed: boolean,
): Promise<CleanupOutcome> {
  const outcome = await client.request({
    type: "cleanup_storage",
    project_id: projectId,
    request,
    confirmed,
  });
  return expectOutput(outcome, "cleanup", "cleanup_storage").outcome;
}

/**
 * Sets the device budget for build output (`set_build_budget`); `null` returns
 * to the default for the disk.
 */
export async function setBuildBudget(
  client: DaemonClient,
  bytes: number | null,
): Promise<void> {
  const outcome = await client.request({
    type: "set_build_budget",
    bytes: bytes ?? undefined,
  });
  expectOutput(outcome, "done", "set_build_budget");
}

export type StorageChangedHandler = (projectId: ProjectId) => void;

/**
 * Subscribes to `storage_changed`. Returns an unsubscribe function.
 */
export function onStorageChanged(
  client: DaemonClient,
  handler: StorageChangedHandler,
): () => void {
  if (typeof client.subscribe !== "function") {
    return () => undefined;
  }
  return client.subscribe((event) => {
    if (event.type === "storage_changed") {
      handler(event.project_id);
    }
  });
}
