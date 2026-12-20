import { signal } from "nsh";
import { errorMessage, getPlanPhase, type DaemonClient } from "../../api";
import type { PhaseDetail, PhaseId, ProjectId } from "../../generated";

export type PlanPhaseExpand = ReturnType<typeof createPlanPhaseExpand>;

/**
 * Expanded phase ids and their `GetPlanPhase` details. Expansion survives
 * overview reloads; details refresh when the plan changes.
 */
export function createPlanPhaseExpand(options: {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly alive: () => boolean;
}) {
  const expanded = signal<ReadonlySet<string>>(new Set());
  const details = signal<ReadonlyMap<string, PhaseDetail>>(new Map());
  const loadingIds = signal<ReadonlySet<string>>(new Set());
  const errors = signal<ReadonlyMap<string, string>>(new Map());
  const generation = new Map<string, number>();

  function isExpanded(id: PhaseId): boolean {
    return expanded().has(id);
  }

  function detailOf(id: PhaseId): PhaseDetail | null {
    return details().get(id) ?? null;
  }

  function errorOf(id: PhaseId): string | null {
    return errors().get(id) ?? null;
  }

  function loadingOf(id: PhaseId): boolean {
    return loadingIds().has(id);
  }

  async function load(id: PhaseId): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    const next = (generation.get(id) ?? 0) + 1;
    generation.set(id, next);
    loadingIds.update((current) => new Set(current).add(id));
    try {
      const detail = await getPlanPhase(client, projectId, id);
      if (!options.alive() || generation.get(id) !== next) {
        return;
      }
      details.update((current) => {
        const copy = new Map(current);
        copy.set(id, detail);
        return copy;
      });
      errors.update((current) => {
        if (!current.has(id)) {
          return current;
        }
        const copy = new Map(current);
        copy.delete(id);
        return copy;
      });
    } catch (error) {
      if (options.alive() && generation.get(id) === next) {
        errors.update((current) => {
          const copy = new Map(current);
          copy.set(id, errorMessage(error));
          return copy;
        });
      }
    } finally {
      if (options.alive() && generation.get(id) === next) {
        loadingIds.update((current) => {
          const copy = new Set(current);
          copy.delete(id);
          return copy;
        });
      }
    }
  }

  async function toggle(id: PhaseId): Promise<void> {
    if (expanded().has(id)) {
      expanded.update((current) => {
        const copy = new Set(current);
        copy.delete(id);
        return copy;
      });
      return;
    }
    expanded.update((current) => new Set(current).add(id));
    await load(id);
  }

  async function refreshExpanded(): Promise<void> {
    const ids = [...expanded()];
    await Promise.all(ids.map((id) => load(id)));
  }

  function dropMissing(phaseIds: readonly PhaseId[]): void {
    const keep = new Set(phaseIds);
    expanded.update((current) => {
      const next = new Set([...current].filter((id) => keep.has(id)));
      return next.size === current.size ? current : next;
    });
  }

  return {
    expanded,
    details,
    isExpanded,
    detailOf,
    errorOf,
    loadingOf,
    toggle,
    refreshExpanded,
    dropMissing,
  };
}
