import { effect } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, PermissionMode, ProviderInfo } from "../../generated";
import { ComposerChip, ProviderLogo, displayNameOf } from "../../ui";
import {
  DEFAULT_PERMISSION_MODE,
  PermissionModeSelect,
  createPermissionModeChange,
} from "../permissions";
import { createModelCatalog, modelLabel } from "../settings/model-catalog";
import { isTerminalAgentStatus } from "./agent-actions";

export type ComposerToolbarProps = {
  /** The agent this composer talks to; absent before the coordinator exists. */
  readonly agent?: Agent;
  readonly client?: DaemonClient;
  readonly providers?: readonly ProviderInfo[];
  readonly disabled?: boolean;
  /** Mode picked before the agent exists, and where to keep it. */
  readonly pendingMode?: PermissionMode;
  readonly onPendingMode?: (mode: PermissionMode) => void;
};

/**
 * Composer toolbar chips: provider · model, reasoning effort and permission mode.
 * Model and effort only show what the agent runs with.
 */
export function ComposerToolbar(props: ComposerToolbarProps) {
  const modeChange = createPermissionModeChange();
  const catalog = props.client != null ? createModelCatalog(props.client) : null;
  effect(() => {
    const agent = props.agent;
    if (agent != null && catalog != null) {
      void catalog.loadModels(agent.model.provider).catch(() => undefined);
    }
  });
  const mode = (): PermissionMode =>
    props.agent?.permission_mode ?? props.pendingMode ?? DEFAULT_PERMISSION_MODE;
  const showMode = () =>
    props.agent == null
      ? props.onPendingMode != null
      : !isTerminalAgentStatus(props.agent.status);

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
          <ModelChips
            agent={agent()}
            providers={props.providers ?? []}
            modelText={modelLabel(
              agent().model.model,
              catalog?.modelsFor(agent().model.provider) ?? null,
            )}
          />
        )}
      </If>
      <If when={showMode()}>
        <PermissionModeSelect
          variant="chip"
          testID="composer-permission-mode"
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

function ModelChips(props: {
  readonly agent: Agent;
  readonly providers: readonly ProviderInfo[];
  readonly modelText: string;
}) {
  const provider = () => displayNameOf(props.agent.model.provider, props.providers);
  const effort = () => props.agent.model.reasoning_effort ?? "";
  return (
    <>
      <ComposerChip
        testID="composer-model"
        leading={
          <ProviderLogo
            provider={props.agent.model.provider}
            size={16}
            displayName={provider()}
          />
        }
        label={provider()}
        detail={props.modelText}
        accessibilityLabel={`Provider and model: ${provider()} ${props.modelText}`}
        tooltip="Provider and model"
      />
      <If when={effort() !== ""}>
        <ComposerChip
          testID="composer-effort"
          icon="lightbulb"
          label={effort()}
          accessibilityLabel={`Reasoning effort: ${effort()}`}
          tooltip="Reasoning effort"
        />
      </If>
    </>
  );
}
