import { cleanup, signal } from "nsh";
import {
  errorMessage,
  getMemoryRecord,
  listAgents,
  onMemoryChanged,
  searchMemory,
  type DaemonClient,
  type MemoryHit,
  type MemoryRecordView,
  type MemorySearchView,
  type SearchKind,
} from "../../api";
import type { Agent, ProjectId } from "../../generated";
import { waitUntilOpen } from "../storage/wait-open";
import {
  emptyAddRecordDraft,
  type AddRecordDraft,
  type AddRecordErrors,
} from "./add-record-form";
import {
  hitKey,
  isRecordHit,
  isSearchOnlyChip,
  isStaticHit,
  MEMORY_CHIPS,
  RECORD_SEARCH_DEBOUNCE_MS,
  type MemoryChipId,
} from "./record-kinds";
import { createRecordsMutations } from "./records-mutations";

export type RecordsController = ReturnType<typeof createRecordsController>;

export type RecordsControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly nowMs?: () => number;
};

/**
 * Search, selection, edit, delete and add-record state for the Memory screen.
 */
export function createRecordsController(options: RecordsControllerOptions) {
  const query = signal("");
  const chip = signal<MemoryChipId>("all");
  const results = signal<MemorySearchView | null>(null);
  const searching = signal(false);
  const searchError = signal<string | null>(null);
  const selectedKey = signal<string | null>(null);
  const record = signal<MemoryRecordView | null>(null);
  const recordError = signal<string | null>(null);
  const agents = signal<readonly Agent[]>([]);
  const editing = signal(false);
  const editBody = signal("");
  const editError = signal<string | null>(null);
  const saving = signal(false);
  const deleteOpen = signal(false);
  const addOpen = signal(false);
  const addDraft = signal<AddRecordDraft>(emptyAddRecordDraft());
  const addErrors = signal<AddRecordErrors>({});
  const addSubmitError = signal<string | null>(null);
  let alive = true;
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;
  let searchGen = 0;
  let unsub: (() => void) | null = null;

  cleanup(() => {
    dispose();
  });

  const mutations = createRecordsMutations({
    getClient: () => options.getClient(),
    getProjectId: () => options.getProjectId(),
    alive: () => alive,
    record,
    selectedKey,
    recordError,
    editing,
    editBody,
    editError,
    saving,
    deleteOpen,
    addOpen,
    addDraft,
    addErrors,
    addSubmitError,
    runSearch,
  });

  function nowMs(): number {
    return options.nowMs?.() ?? Date.now();
  }

  function kinds(): readonly SearchKind[] {
    return MEMORY_CHIPS.find((item) => item.id === chip())?.kinds ?? [];
  }

  function hits(): readonly MemoryHit[] {
    return results()?.hits ?? [];
  }

  function selectedHit(): MemoryHit | null {
    const key = selectedKey();
    if (key == null) {
      return null;
    }
    return hits().find((hit) => hitKey(hit) === key) ?? null;
  }

  function bind(client: DaemonClient): void {
    if (unsub != null) {
      return;
    }
    unsub = onMemoryChanged(client, (project) => {
      if (project === options.getProjectId()) {
        void refresh();
      }
    });
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      searchError.set("Daemon unreachable");
      return;
    }
    await waitUntilOpen(client, () => alive);
    if (!alive) {
      return;
    }
    bind(client);
    await loadAgents(client);
    await runSearch();
  }

  async function refresh(): Promise<void> {
    await runSearch();
    const current = record();
    if (current != null) {
      await loadRecord(current.id);
    }
  }

  async function loadAgents(client: DaemonClient): Promise<void> {
    const projectId = options.getProjectId();
    if (projectId == null) {
      return;
    }
    try {
      agents.set(await listAgents(client, projectId, true));
    } catch {
      agents.set([]);
    }
  }

  function setQuery(next: string): void {
    query.set(next);
    if (next.trim() === "" && isSearchOnlyChip(chip())) {
      chip.set("all");
    }
    if (debounceTimer != null) {
      clearTimeout(debounceTimer);
    }
    debounceTimer = setTimeout(() => {
      debounceTimer = null;
      void runSearch();
    }, RECORD_SEARCH_DEBOUNCE_MS);
  }

  function setChip(next: MemoryChipId): void {
    chip.set(next);
    void runSearch();
  }

  async function runSearch(): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    const gen = (searchGen += 1);
    searching.set(true);
    searchError.set(null);
    try {
      await waitUntilOpen(client, () => alive);
      const view = await searchMemory(client, {
        projectId,
        query: query().trim(),
        kinds: kinds(),
      });
      if (!alive || gen !== searchGen) {
        return;
      }
      results.set(view);
      keepOrSelectFirst(view.hits);
    } catch (caught) {
      if (alive && gen === searchGen) {
        searchError.set(errorMessage(caught));
      }
    } finally {
      if (alive && gen === searchGen) {
        searching.set(false);
      }
    }
  }

  function keepOrSelectFirst(nextHits: readonly MemoryHit[]): void {
    const key = selectedKey();
    if (key != null && nextHits.some((hit) => hitKey(hit) === key)) {
      return;
    }
    const first = nextHits[0];
    if (first == null || isStaticHit(first.kind)) {
      selectedKey.set(null);
      record.set(null);
      editing.set(false);
      return;
    }
    void selectHit(first);
  }

  async function selectHit(hit: MemoryHit): Promise<void> {
    if (isStaticHit(hit.kind)) {
      return;
    }
    selectedKey.set(hitKey(hit));
    editing.set(false);
    editError.set(null);
    recordError.set(null);
    if (!isRecordHit(hit.kind, hit.record_id)) {
      record.set(null);
      return;
    }
    await loadRecord(hit.record_id as string);
  }

  async function loadRecord(recordId: string): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    try {
      const next = await getMemoryRecord(client, projectId, recordId);
      if (alive) {
        record.set(next);
      }
    } catch (caught) {
      if (alive) {
        record.set(null);
        recordError.set(errorMessage(caught));
      }
    }
  }

  function dispose(): void {
    alive = false;
    if (debounceTimer != null) {
      clearTimeout(debounceTimer);
      debounceTimer = null;
    }
    unsub?.();
    unsub = null;
  }

  return {
    query,
    chip,
    results,
    searching,
    searchError,
    selectedKey,
    record,
    recordError,
    agents,
    editing,
    editBody,
    editError,
    saving,
    deleteOpen,
    addOpen,
    addDraft,
    addErrors,
    addSubmitError,
    nowMs,
    hits,
    selectedHit,
    kinds,
    reload,
    setQuery,
    setChip,
    selectHit,
    dispose,
    ...mutations,
  };
}
