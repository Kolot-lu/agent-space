import { signal } from "nsh";
import type { ProjectId } from "../../generated";
import { nshStorage, type StoragePort } from "../notifications/ports";

const RECENT_KEY = "kas.projects.recent";
const KEEP = 20;

/**
 * Most recently opened projects (most recent first), kept on this device between launches.
 */
export function createRecentProjects(storage: StoragePort = nshStorage) {
  const ids = signal<readonly ProjectId[]>([]);

  function touch(id: ProjectId): void {
    const next = [id, ...ids().filter((other) => other !== id)].slice(0, KEEP);
    ids.set(next);
    void storage.setItem(RECENT_KEY, JSON.stringify(next)).catch(() => undefined);
  }

  Promise.resolve()
    .then(() => storage.getItem(RECENT_KEY))
    .then(
      (raw) => {
        const stored = parseIds(raw);
        // Opens made before storage answered stay first.
        ids.set([...ids(), ...stored.filter((id) => !ids().includes(id))].slice(0, KEEP));
      },
      () => undefined,
    );

  return { ids, touch };
}

export type RecentProjects = ReturnType<typeof createRecentProjects>;

function parseIds(raw: string | null): ProjectId[] {
  if (raw == null || raw === "") {
    return [];
  }
  try {
    const value: unknown = JSON.parse(raw);
    return Array.isArray(value)
      ? value.filter((item): item is ProjectId => typeof item === "string")
      : [];
  } catch {
    return [];
  }
}
