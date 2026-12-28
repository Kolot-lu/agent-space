import type { DevicePermission } from "../generated";
import { signal } from "nsh";
import { errorMessage, listProjects, type DaemonClient } from "../api";
import type { Project, ProjectId } from "../generated";
import type { ProjectDevice } from "../features/projects";
import { ALL_DEVICES, LOCAL_DEVICE, type DeviceEntry } from "./devices/model";

type Box<T> = { (): T; set: (value: T) => void };

export type ProjectDevicesDeps = {
  readonly entries: () => readonly DeviceEntry[];
  readonly clientOf: (device: string) => DaemonClient | null;
  readonly filter: () => string;
  readonly projects: Box<Project[] | null>;
  readonly projectsError: Box<string | null>;
  readonly projectsLoading: Box<boolean>;
};

/** Which device each project lives on, and the combined / filtered project lists. */
export function createProjectDevices(deps: ProjectDevicesDeps) {
  const deviceByProject = signal<Readonly<Record<string, string>>>({});

  let latest = 0;

  const deviceOf = (project: ProjectId): string =>
    deviceByProject()[project] ?? LOCAL_DEVICE;

  function note(project: Project, device: string): void {
    deviceByProject.set({ ...deviceByProject(), [project.id]: device });
  }

  /**
   * Lists projects of every online device; one failing device never hides the others. A
   * device that cannot be asked keeps the projects read before, so an open one stays open.
   */
  async function loadAll(): Promise<void> {
    latest += 1;
    const run = latest;
    deps.projectsLoading.set(true);
    deps.projectsError.set(null);
    const entries = deps.entries();
    const online = entries.filter((e) => e.state === "online");
    const results = await Promise.all(
      online.map(async (entry) => {
        const client = deps.clientOf(entry.id);
        if (client == null || client.status !== "open") {
          return { entry, projects: [] as Project[], error: "unreachable" };
        }
        try {
          return { entry, projects: await listProjects(client), error: null };
        } catch (error) {
          return { entry, projects: [] as Project[], error: errorMessage(error) };
        }
      }),
    );
    if (run !== latest) {
      return; // a newer load sees devices this one missed
    }
    const map: Record<string, string> = {};
    const all: Project[] = [];
    for (const result of results) {
      for (const project of result.projects) {
        map[project.id] = result.entry.id;
        all.push(project);
      }
    }
    const answered = new Set(results.filter((r) => r.error == null).map((r) => r.entry.id));
    for (const project of deps.projects() ?? []) {
      const device = deviceOf(project.id);
      const away = entries.some((e) => !e.local && e.id === device) && !answered.has(device);
      if (away && map[project.id] == null) {
        map[project.id] = device;
        all.push(project);
      }
    }
    deviceByProject.set(map);
    const local = results.find((r) => r.entry.local);
    if (local?.error != null && all.length === 0) {
      deps.projectsError.set(local.error);
      deps.projects.set(null);
    } else {
      deps.projects.set(all);
    }
    deps.projectsLoading.set(false);
  }

  /** Projects the switcher selection shows. */
  function visible(): Project[] | null {
    const all = deps.projects();
    if (all == null || deps.filter() === ALL_DEVICES) {
      return all;
    }
    return all.filter((p) => deviceOf(p.id) === deps.filter());
  }

  return { deviceOf, note, loadAll, visible, deviceByProject };
}

export type ProjectDevices = ReturnType<typeof createProjectDevices>;

/** Devices as the projects feature sees them. */
export function projectDeviceList(
  entries: readonly DeviceEntry[],
  permissionOf?: (id: string) => DevicePermission | null,
): ProjectDevice[] {
  return entries.map((e) => ({
    id: e.id,
    name: e.name,
    remote: !e.local,
    online: e.state === "online",
    viewOnly: permissionOf?.(e.id) === "view_only",
  }));
}
