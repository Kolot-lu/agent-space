import { Text, View } from "nsh";
import type { Agent, LimitState, PermissionMode } from "../../generated";
import {
  AgentCommandLine,
  type AgentCommandHint,
} from "../commands";
import { PermissionModeSelect } from "../permissions";
import { Badge, Chip, ProviderModelChip } from "../../ui";
import { AgentDetailActions } from "./agent-detail-actions";
import type { AgentActionHandlers, AgentRunAction } from "./agent-actions-props";
import { AgentLimitPill } from "./agent-limit-pill";
import { isTerminalAgentStatus } from "./agent-actions";
import { mapAgentStatus } from "./agent-status";
import {
  formatTokenCount,
  formatTokenUsageDetail,
  totalTokens,
} from "./token-format";

export type AgentDetailHeaderProps = {
  readonly agent: Agent;
  readonly busy?: boolean;
  readonly clientPresent: boolean;
  readonly waitLabel?: string | null;
  readonly showLimit: boolean;
  readonly limit: LimitState | null;
  readonly nowMs?: number;
  readonly commandHint: AgentCommandHint | null;
  readonly onSelectCommands?: () => void;
  readonly providerLabel: string;
  readonly modelLabel: string;
  readonly modeBusy: boolean;
  readonly modeError: string | null;
  readonly onChangeMode: (mode: PermissionMode) => void;
  readonly runAction: AgentRunAction;
} & AgentActionHandlers;

/**
 * Agent name, status, permission mode, and pause/resume/stop in the chat header.
 */
export function AgentDetailHeader(props: AgentDetailHeaderProps) {
  return (
    <View class="px-5 py-3 border-b border-border gap-2 flex-none">
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text
          testID="workspace-detail-name"
          class="text-[15px] leading-[20px] font-semibold text-foreground"
        >
          {props.agent.name}
        </Text>
        <If
          when={props.showLimit}
          else={
            <Badge
              testID="workspace-detail-status"
              status={
                props.waitLabel != null && props.waitLabel !== ""
                  ? "waiting"
                  : mapAgentStatus(props.agent.status).kind
              }
              label={
                props.waitLabel != null && props.waitLabel !== ""
                  ? props.waitLabel
                  : mapAgentStatus(props.agent.status).label
              }
            />
          }
        >
          <AgentLimitPill limit={props.limit!} nowMs={props.nowMs} />
        </If>
        <If when={props.commandHint}>
          {(hint) => (
            <AgentCommandLine
              testID="workspace-detail-waiting"
              hint={hint()}
              onPress={props.onSelectCommands}
              class="max-w-[420px]"
            />
          )}
        </If>
        <View class="flex-1" />
        <If when={!isTerminalAgentStatus(props.agent.status)}>
          <PermissionModeSelect
            testID="agent-permission-mode"
            value={props.agent.permission_mode}
            onChange={props.onChangeMode}
            disabled={props.busy === true || !props.clientPresent}
            busy={props.modeBusy}
            error={props.modeError}
          />
        </If>
        <AgentDetailActions
          agent={props.agent}
          busy={props.busy}
          onPause={props.onPause}
          onResume={props.onResume}
          onStop={props.onStop}
          runAction={props.runAction}
        />
      </View>
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text
          testID="workspace-detail-role"
          class="text-[12px] leading-[16px] text-muted-foreground"
        >
          {props.agent.role}
        </Text>
        <Text class="text-[12px] text-fg-3">·</Text>
        <ProviderModelChip
          testID="workspace-detail-model"
          provider={props.agent.model.provider}
          displayName={props.providerLabel}
          model={props.modelLabel}
        />
        <If when={totalTokens(props.agent.token_usage) > 0}>
          <Chip
            testID="workspace-detail-tokens"
            label="Tokens"
            value={formatTokenCount(totalTokens(props.agent.token_usage))}
            accessibilityLabel={formatTokenUsageDetail(props.agent.token_usage)}
            tooltip={formatTokenUsageDetail(props.agent.token_usage)}
          />
        </If>
      </View>
    </View>
  );
}
