import { computed, effect, signal, untracked } from "nsh";
import {
  errorMessage,
  listAgents,
  listChangesets,
  undoChange,
  type DaemonClient,
} from "../../api";
import type { Agent, ChangesetDto, ChangesetId, ProjectId } from "../../generated";
import { newestFirst } from "./change-history-map";
import { bindChangesetReload, createLoadGate, settleLoad } from "./changeset-load";

const HISTORY_LIMIT = 100;

export type HistoryController = ReturnType<typeof createHistoryController>;

/**
 * Loads project changesets newest first, reloads on `changeset_changed`,
 * and undoes a whole changeset.
 */
export function createHistoryController(options: {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
}) {
  const sheets = signal<readonly ChangesetDto[]>([]);
  const agents = signal<readonly Agent[]>([]);
  const expanded = signal<Readonly<Record<string, boolean>>>({});
  const loading = signal(true);
  const acting = signal(false);
  const error = signal<string | null>(null);
  const gate = createLoadGate();

  async function load(): Promise<void> {
    const client = untracked(() => options.client());
    const project = untracked(() => options.project());
    await settleLoad(
      gate,
      loading,
      error,
      () =>
        Promise.all([
          listChangesets(client, project, false, HISTORY_LIMIT),
          listAgents(client, project, true),
        ]),
      ([nextSheets, nextAgents]) => {
        sheets.set(newestFirst(nextSheets));
        agents.set(nextAgents);
      },
    );
  }

  async function undo(id: ChangesetId): Promise<void> {
    acting.set(true);
    error.set(null);
    try {
      await undoChange(options.client(), options.project(), id);
      await load();
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      acting.set(false);
    }
  }

  function toggle(id: ChangesetId): void {
    expanded.update((current) => ({
      ...current,
      [id]: current[id] !== true,
    }));
  }

  function isExpanded(id: ChangesetId): boolean {
    return expanded()[id] === true;
  }

  // By value: a saved project must not read the history again.
  const shownProject = computed(options.project);
  const shownClient = computed(options.client);
  effect(() => {
    shownProject();
    const client = shownClient();
    void load();
    bindChangesetReload(
      client,
      () => options.project(),
      () => {
        void load();
      },
      gate,
    );
  });

  return {
    sheets,
    agents,
    loading,
    acting,
    error,
    load,
    undo,
    toggle,
    isExpanded,
  };
}
