import { effect, computed } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, PermissionMode, ProjectId, ProviderInfo } from "../../generated";
import {
  DEFAULT_PERMISSION_MODE,
  PermissionModeSelect,
  createPermissionModeChange,
} from "../permissions";
import { createModelCatalog } from "../settings/model-catalog";
import { isTerminalAgentStatus } from "./agent-actions";
import { createCoordinatorProvider } from "./coordinator-provider";
import { contextMeter, type ContextMeter } from "./context-meter";
import { ContextMeterChip } from "./context-meter-chip";
import { ModelChips } from "./model-chips";

export type ComposerToolbarProps = {
  /** The agent this composer talks to; absent before the coordinator exists. */
  readonly agent?: Agent;
  readonly client?: DaemonClient;
  readonly providers?: readonly ProviderInfo[];
  readonly disabled?: boolean;
  /** Before the agent exists: the project, to know which provider it will run on. */
  readonly projectId?: ProjectId;
  /** Mode picked before the agent exists, and where to keep it. */
  readonly pendingMode?: PermissionMode;
  readonly onPendingMode?: (mode: PermissionMode) => void;
};

/**
 * Composer toolbar chips: provider · model, reasoning effort, context meter and permission
 * mode. Model and effort switch the live agent; the meter shows how full its context is.
 */
export function ComposerToolbar(props: ComposerToolbarProps) {
  const modeChange = createPermissionModeChange();
  const catalog = props.client != null ? createModelCatalog(() => props.client!) : null;
  // The provider only: a failed load must not be asked again on every save of the agent.
  const provider = computed(() => props.agent?.model.provider ?? null);
  effect(() => {
    const id = provider();
    if (id != null && catalog != null) {
      void catalog.loadModels(id).catch(() => undefined);
    }
  });
  const nextProvider = createCoordinatorProvider(
    () => (props.agent == null ? props.client : undefined),
    () => props.projectId,
  );
  const mode = (): PermissionMode =>
    props.agent?.permission_mode ?? props.pendingMode ?? DEFAULT_PERMISSION_MODE;
  const showMode = () =>
    props.agent == null
      ? props.onPendingMode != null
      : !isTerminalAgentStatus(props.agent.status);

  const meter = (agent: Agent): ContextMeter | null =>
    contextMeter(
      agent.context_usage,
      catalog
        ?.modelsFor(agent.model.provider)
        ?.find((option) => option.id === agent.model.model)?.context_window,
    );

  function changeMode(next: PermissionMode): void {
    const agent = props.agent;
    if (agent == null) {
      props.onPendingMode?.(next);
    } else if (props.client != null) {
      void modeChange.apply(props.client, agent, next);
    }
  }

  return (
    <>
      <If when={props.agent}>
        {(agent) => (
          <>
            <ModelChips
              agent={agent()}
              client={props.client}
              providers={props.providers ?? []}
              models={catalog?.modelsFor(agent().model.provider) ?? null}
              disabled={props.disabled}
            />
            <If when={meter(agent()) != null}>
              <ContextMeterChip meter={meter(agent()) as ContextMeter} testID="composer-context" />
            </If>
          </>
        )}
      </If>
      <If when={showMode()}>
        <PermissionModeSelect
          variant="chip"
          testID="composer-permission-mode"
          provider={props.agent?.model.provider ?? nextProvider()}
          value={mode()}
          onChange={changeMode}
          disabled={props.disabled === true || (props.agent != null && props.client == null)}
          busy={modeChange.busy()}
          error={modeChange.error()}
        />
      </If>
    </>
  );
}
