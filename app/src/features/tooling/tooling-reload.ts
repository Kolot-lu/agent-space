import { cleanup } from "nsh";
import { approveChange, listChangesets, rejectChange } from "../../api/changesets";
import { errorMessage, type DaemonClient } from "../../api";
import { getModelSettings } from "../../api/settings";
import type { ChangesetDto, ModelSettings, ProjectId } from "../../generated";

const OPEN_LIMIT = 50;

export { OPEN_LIMIT };

/** Role list and open changesets shared by the MCP and Skills screens. */
export async function loadSettingsAndSheets(
  client: DaemonClient,
  project: ProjectId,
): Promise<readonly [ModelSettings, ChangesetDto[]]> {
  return Promise.all([
    getModelSettings(client, project),
    listChangesets(client, project, true, OPEN_LIMIT),
  ]);
}

type LoadSignals<T> = {
  readonly apply: (value: T) => void;
  readonly error: { set: (value: string | null) => void };
  readonly loading: { set: (value: boolean) => void };
  readonly alive: () => boolean;
};

/** Loads a tooling page and stores the error or the loaded value. */
export async function loadToolingPage<T>(
  load: () => Promise<T>,
  signals: LoadSignals<T>,
): Promise<void> {
  try {
    const value = await load();
    if (!signals.alive()) {
      return;
    }
    signals.apply(value);
    signals.error.set(null);
  } catch (caught) {
    if (signals.alive()) {
      signals.error.set(errorMessage(caught));
    }
  } finally {
    if (signals.alive()) {
      signals.loading.set(false);
    }
  }
}

/** Approves or rejects a pending tooling request, then reloads. */
export function changeActions(
  client: DaemonClient,
  project: ProjectId,
  reload: () => Promise<void>,
): {
  readonly approve: (changesetId: string) => Promise<void>;
  readonly reject: (changesetId: string) => Promise<void>;
} {
  return {
    approve: async (changesetId) => {
      await approveChange(client, project, changesetId);
      await reload();
    },
    reject: async (changesetId) => {
      await rejectChange(client, project, changesetId);
      await reload();
    },
  };
}

/** Reloads a tooling screen when the project tooling or changesets change. */
export function bindToolingReload(
  client: DaemonClient,
  project: ProjectId,
  reload: () => Promise<void>,
  stop: () => void,
): void {
  void reload();
  const unsubscribe = client.subscribe((event) => {
    if (
      (event.type === "tooling_changed" || event.type === "changeset_changed") &&
      event.project === project
    ) {
      void reload();
    }
  });
  cleanup(() => {
    stop();
    unsubscribe();
  });
}
