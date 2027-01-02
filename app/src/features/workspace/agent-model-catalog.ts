import { computed, effect } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent } from "../../generated";
import { createModelCatalog, type ModelCatalog } from "../settings/model-catalog";

/**
 * The model catalog of the agent's provider, or null without a daemon. Models load when the
 * provider changes, not on every save of the agent, so a failed load is not asked again.
 */
export function createAgentModelCatalog(props: {
  readonly client?: DaemonClient;
  readonly agent?: Agent | null;
}): ModelCatalog | null {
  const catalog = props.client != null ? createModelCatalog(() => props.client!) : null;
  const provider = computed(() => props.agent?.model.provider ?? null);
  effect(() => {
    const id = provider();
    if (id != null && catalog != null) {
      void catalog.loadModels(id).catch(() => undefined);
    }
  });
  return catalog;
}
