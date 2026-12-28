import type { Event, ProjectId } from "../generated";
import type { DaemonClient } from "./client";
import { getProjectIcon } from "./projects";

/**
 * In-memory project icon bytes keyed by project id.
 * Loads once via {@link getProjectIcon}; clears on identity events.
 */
export type ProjectIconCache = {
  /** Data-URL for the PNG, or `null` when loading failed / not an image. */
  getDataUrl: (id: ProjectId) => Promise<string | null>;
  /** Drops a cached entry (or all when `id` is omitted). */
  invalidate: (id?: ProjectId) => void;
  /** Drops the icons that did not load, so they are asked for again. */
  dropFailures: () => void;
  /** Subscribes to daemon events that should clear icons. */
  bindEvents: (client: DaemonClient) => () => void;
};

/**
 * Builds a per-session icon cache. Pass the same instance to every
 * {@link ProjectIcon} that needs image bytes.
 */
export function createProjectIconCache(client: DaemonClient): ProjectIconCache {
  const pending = new Map<ProjectId, Promise<string | null>>();

  /** Entries that hold real bytes; the others are in flight or failed. */
  const loaded = new Set<ProjectId>();

  function invalidate(id?: ProjectId): void {
    if (id == null) {
      pending.clear();
      loaded.clear();
      return;
    }
    pending.delete(id);
    loaded.delete(id);
  }

  function dropFailures(): void {
    for (const id of [...pending.keys()]) {
      if (!loaded.has(id)) {
        pending.delete(id);
      }
    }
  }

  function getDataUrl(id: ProjectId): Promise<string | null> {
    const hit = pending.get(id);
    if (hit != null) {
      return hit;
    }
    const load = getProjectIcon(client, id)
      .then((icon) => {
        loaded.add(id);
        return `data:${icon.mime};base64,${icon.data_base64}`;
      })
      .catch(() => null);
    pending.set(id, load);
    return load;
  }

  function bindEvents(eventClient: DaemonClient): () => void {
    return eventClient.subscribe((event: Event) => {
      if (
        event.type === "project_saved" ||
        event.type === "project_identity_changed_by_coordinator"
      ) {
        invalidate(event.project.id);
        return;
      }
      if (event.type === "project_deleted") {
        invalidate(event.id);
      }
    });
  }

  return { getDataUrl, invalidate, dropFailures, bindEvents };
}
