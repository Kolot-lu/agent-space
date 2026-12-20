import type { Event, Overlap, ProjectId } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Overlapping active-task pairs for a project (`get_overlaps`).
 */
export async function getOverlaps(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<Overlap[]> {
  const outcome = await client.request({
    type: "get_overlaps",
    project_id: projectId,
  });
  return expectOutput(outcome, "overlaps", "get_overlaps").overlaps;
}

export type OverlapsChangedHandler = (projectId: ProjectId) => void;

/**
 * Subscribes to `overlaps_changed` events. Returns an unsubscribe function.
 */
export function onOverlapsChanged(
  client: DaemonClient,
  handler: OverlapsChangedHandler,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "overlaps_changed") {
      handler(event.project_id);
    }
  });
}
