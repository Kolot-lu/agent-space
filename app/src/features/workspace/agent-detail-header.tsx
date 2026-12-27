import { Text, View } from "nsh";
import type { Agent, LimitState } from "../../generated";
import {
  AgentCommandLine,
  type AgentCommandHint,
} from "../commands";
import type { AgentSessionFacts } from "../sessions";
import { Badge, Chip, ProviderModelChip } from "../../ui";
import { AgentDetailActions } from "./agent-detail-actions";
import type { AgentActionHandlers, AgentRunAction } from "./agent-actions-props";
import { AgentLimitPill } from "./agent-limit-pill";
import { agentSessionAction } from "./agent-actions";
import { agentStatusPillLabel, mapAgentStatus, type AgentFacts } from "./agent-status";
import {
  formatTokenCount,
  formatTokenUsageDetail,
  totalTokens,
} from "./token-format";

export type AgentDetailHeaderProps = {
  readonly agent: Agent;
  readonly busy?: boolean;
  readonly waitLabel?: string | null;
  readonly showLimit: boolean;
  readonly limit: LimitState | null;
  readonly nowMs?: number;
  readonly commandHint: AgentCommandHint | null;
  readonly onSelectCommands?: () => void;
  readonly providerLabel: string;
  readonly modelLabel: string;
  readonly runAction: AgentRunAction;
  /** Session slot facts from the sessions store (queue position, closed limit wait). */
  readonly session?: AgentSessionFacts;
  readonly facts?: AgentFacts;
} & AgentActionHandlers;


/**
 * Agent name, status, and pause/resume/stop in the chat header.
 */
export function AgentDetailHeader(props: AgentDetailHeaderProps) {
  const queuePosition = () => props.session?.queuePosition ?? null;
  const view = () => mapAgentStatus(props.agent.status, queuePosition(), props.facts);
  // A question with the user is in the state itself; a wait for the coordinator is not.
  const waiting = () =>
    props.waitLabel != null && props.waitLabel !== "" && view().kind !== "question";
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
              status={waiting() ? "waiting" : view().kind}
              label={waiting() ? props.waitLabel! : agentStatusPillLabel(view())}
              tooltip={waiting() ? undefined : view().tooltip}
            />
          }
        >
          <AgentLimitPill limit={props.limit!} nowMs={props.nowMs} />
          <If when={props.session?.limitAsleep === true}>
            <Badge testID="workspace-detail-limit-asleep" status="asleep" label="asleep" />
          </If>
        </If>
        <If when={props.session?.keptAwake === true}>
          <Chip
            testID="workspace-detail-kept-awake"
            icon="terminal"
            label="Kept awake: dev server running"
          />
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
        <View class="flex-row items-center gap-2 flex-none">
          <AgentDetailActions
            agent={props.agent}
            busy={props.busy}
            onPause={props.onPause}
            onResume={props.onResume}
            onStop={props.onStop}
            onRemove={props.onRemove}
            onSession={props.onSession}
            session={agentSessionAction(
              props.agent.status,
              queuePosition() != null,
              props.session?.limitAsleep === true,
            )}
            runAction={props.runAction}
          />
        </View>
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
