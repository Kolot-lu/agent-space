import { cleanup, computed, effect, signal } from "nsh";
import {
  getStorage,
  onStorageChanged,
  type DaemonClient,
} from "../../api";
import type { Project, StorageReport } from "../../generated";
import type { DiskBannerModel } from "./disk-banner";
import { waitUntilOpen } from "./wait-open";

const LEVEL_RANK = { ok: 0, warn: 1, pause: 2 } as const;

export type DiskBannerController = ReturnType<typeof createDiskBannerController>;

/**
 * App-wide disk banner from cached `GetStorage` reports. No local thresholds.
 */
export function createDiskBannerController(options: {
  readonly getClient: () => DaemonClient | null;
  readonly getProjects: () => readonly Project[] | null | undefined;
}) {
  const reported = signal<DiskBannerModel | null>(null);
  // Nothing to report without a client or projects; derived so the effect that
  // rebinds never has to write a signal.
  const model = computed(() =>
    options.getClient() == null || (options.getProjects() ?? []).length === 0
      ? null
      : reported(),
  );
  let unsub: (() => void) | null = null;
  let alive = true;

  cleanup(() => {
    alive = false;
    unsub?.();
  });

  async function reload(): Promise<void> {
    const client = options.getClient();
    const projects = options.getProjects() ?? [];
    if (client == null || projects.length === 0) {
      return;
    }
    await waitUntilOpen(client, () => alive);
    if (!alive || client.status !== "open") {
      return;
    }
    const reports: StorageReport[] = [];
    for (const project of projects) {
      try {
        reports.push(await getStorage(client, project.id));
      } catch {
        // Skip a project the daemon cannot describe.
      }
    }
    if (alive) {
      reported.set(bannerFromReports(reports));
    }
  }

  function bind(): void {
    const client = options.getClient();
    unsub?.();
    if (client == null) {
      return;
    }
    unsub = onStorageChanged(client, () => {
      void reload();
    });
    void reload();
  }

  effect(() => {
    options.getClient();
    options.getProjects();
    bind();
  });

  return { model, reload };
}

export function bannerFromReports(
  reports: readonly StorageReport[],
): DiskBannerModel | null {
  let worst: StorageReport | null = null;
  for (const report of reports) {
    if (report.scanning) {
      continue;
    }
    if (
      worst == null ||
      LEVEL_RANK[report.disk.level] > LEVEL_RANK[worst.disk.level]
    ) {
      worst = report;
    }
  }
  if (worst == null || worst.disk.level === "ok") {
    return null;
  }
  return {
    level: worst.disk.level,
    freePercent: worst.disk.free_percent,
    freeBytes: worst.volume_free_bytes,
    neededBytes: worst.disk.needed_bytes,
    autoCleanedBytes: worst.last_auto_cleanup?.freed_bytes,
    projectId: worst.project_id,
  };
}
