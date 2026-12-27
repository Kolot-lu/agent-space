import { Scroll, Text, View, signal } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { Agent, AgentId, PermissionRequest, Project, ProviderInfo } from "../../generated";
import { AgentCommandLine, agentCommandHintFor, type CommandsStore } from "../commands";
import { Badge, Button, IconButton, Panel, ProviderModelChip, displayNameOf } from "../../ui";
import { agentActionFlags, canRemoveAgent } from "./agent-actions";
import { AgentCommandsPanel } from "./agents-page-commands";
import {
  agentsSummary,
  agentsSummaryDetail,
  commandsPanelAgent,
  projectCommandCounts,
} from "./agents-page-model";
import { mapAgentStatus, type AgentFacts } from "./agent-status";
import { sortAgents } from "./sort-agents";
import { formatTokenCount, totalTokens } from "./token-format";

export type AgentControl = "pause" | "resume" | "stop";

export type AgentsPageProps = {
  readonly project: Project;
  readonly agents: readonly Agent[];
  readonly providers?: readonly ProviderInfo[];
  readonly pending: readonly PermissionRequest[];
  readonly commandsStore?: CommandsStore;
  readonly busy?: boolean;
  readonly onOpenAgent: (agent: Agent) => void;
  readonly onControl: (agent: Agent, command: AgentControl) => void;
  readonly onNewAgent?: () => void;
  readonly onRemove?: (agent: Agent) => void;
  readonly onSelectCommands?: () => void;
  readonly factsFor?: (agent: AgentId) => AgentFacts;
};

const COL = {
  agent: "w-[20%] min-w-[140px]",
  model: "w-[19%] min-w-[150px]",
  status: "w-[13%] min-w-[96px]",
  waiting: "flex-1 min-w-[160px]",
  tokens: "w-[64px]",
  actions: "w-[220px]",
};

/**
 * Project Agents page (design `Agents`): summary, agents table, commands of the selected agent.
 */
export function AgentsPage(props: AgentsPageProps) {
  const chosen = signal<AgentId | null>(null);
  const ordered = () => sortAgents(props.agents);
  const summary = () => agentsSummary(props.agents);
  const counts = () => projectCommandCounts(props.commandsStore?.runs() ?? [], props.project.id);
  const panelAgent = () => commandsPanelAgent(props.agents, chosen());
  return (
    <Scroll testID="agents-page" class="flex-1 min-h-0" contentClass="px-6 pt-[18px] pb-6 gap-3.5">
      <View class="flex-row flex-wrap items-center gap-2.5">
        <View class="flex-1 min-w-[240px] gap-0.5">
          <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
            {"Agents & processes"}
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            Select an agent to see the commands it runs.
          </Text>
        </View>
        <If when={props.onNewAgent != null}>
          <Button icon="plus" label="Add agent" testID="agents-page-new" onPress={props.onNewAgent} />
        </If>
      </View>
      <View class="flex-row flex-wrap gap-2.5">
        <SummaryTile
          caption="Agents"
          value={String(summary().total)}
          detail={agentsSummaryDetail(summary())}
        />
        <SummaryTile
          caption="Commands"
          value={String(counts().running)}
          detail={`running · ${counts().queued} queued`}
        />
        <SummaryTile caption="Tokens" value={formatTokenCount(summary().tokens)} detail="this project" />
      </View>
      <Panel testID="agents-page-table" class="overflow-hidden">
        <View class="flex-row items-center gap-3 px-3 h-8 border-b border-border bg-surface-2">
          <HeaderCell class={COL.agent} label="Agent" />
          <HeaderCell class={COL.model} label="Provider · model" />
          <HeaderCell class={COL.status} label="Status" />
          <HeaderCell class={COL.waiting} label="Waiting on" />
          <HeaderCell class={COL.tokens} label="Tokens" />
          <HeaderCell class={COL.actions} label="Actions" />
        </View>
        <Each of={ordered()} key={(agent: Agent) => agent.id}>
          {(agent) => (
            <AgentRow
              agent={agent()}
              page={props}
              selected={panelAgent()?.id === agent().id}
              onChoose={() => chosen.set(agent().id)}
            />
          )}
        </Each>
      </Panel>
      <If when={panelAgent()}>
        {(agent) => (
          <AgentCommandsPanel
            agent={agent()}
            commandsStore={props.commandsStore}
            onOpenAgent={props.onOpenAgent}
            onSelectCommands={props.onSelectCommands}
          />
        )}
      </If>
    </Scroll>
  );
}

function SummaryTile(props: { readonly caption: string; readonly value: string; readonly detail: string }) {
  return (
    <Panel class="flex-1 min-w-[180px] px-3 py-2.5 gap-1">
      <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">{props.caption}</Text>
      <View class="flex-row items-baseline gap-1.5">
        <Text class="text-[13px] font-semibold text-foreground tabular-nums">{props.value}</Text>
        <Text class="text-[12px] text-fg-3 tabular-nums">{props.detail}</Text>
      </View>
    </Panel>
  );
}

function HeaderCell(props: { readonly class: string; readonly label: string }) {
  return (
    <Text class={`${props.class} text-[11px] font-semibold uppercase tracking-wider text-fg-3`}>
      {props.label}
    </Text>
  );
}

function AgentRow(props: {
  readonly agent: Agent;
  readonly page: AgentsPageProps;
  readonly selected: boolean;
  readonly onChoose: () => void;
}) {
  const agent = () => props.agent;
  const status = () => mapAgentStatus(agent().status, null, props.page.factsFor?.(agent().id));
  const flags = () => agentActionFlags(agent().status);
  const pendingCount = () => props.page.pending.filter((r) => r.agent_id === agent().id).length;
  const hint = () =>
    agentCommandHintFor(props.page.commandsStore?.runs() ?? [], agent().id, { includeReason: false });
  const busy = () => props.page.busy === true;
  return (
    <View
      testID={`agents-page-row-${agent().name}`}
      class={[
        "flex-row items-center gap-3 px-3 py-2 border-b border-border min-h-[48px]",
        props.selected ? "bg-surface-2" : "",
      ].join(" ")}
    >
      <View class={`${COL.agent} flex-row items-center gap-1`}>
        <IconButton
          icon={props.selected ? "chev-down" : "chev-right"}
          size="sm"
          variant="ghost"
          accessibilityLabel={`Show commands of ${agent().name}`}
          testID={`agents-page-choose-${agent().name}`}
          onPress={props.onChoose}
        />
        <NshButton
          testID={`agents-page-open-${agent().name}`}
          accessibilityLabel={`Open ${agent().name} chat`}
          onPress={() => props.page.onOpenAgent(agent())}
          class="flex-1 min-w-0 gap-0.5 rounded-(--radius) hover:opacity-80"
        >
          <Text class="text-[13px] font-semibold text-foreground truncate">{agent().name}</Text>
          <Text class="text-[11.5px] text-fg-3 truncate">{agent().role}</Text>
        </NshButton>
      </View>
      <View class={COL.model}>
        <ProviderModelChip
          provider={agent().model.provider}
          displayName={displayNameOf(agent().model.provider, props.page.providers ?? [])}
          model={agent().model.model}
        />
      </View>
      <View class={COL.status}>
        <Badge
          status={status().kind}
          label={pendingCount() > 0 ? `${status().label} · ${pendingCount()}` : status().label}
          testID={`agents-page-status-${agent().name}`}
          tooltip={status().tooltip}
        />
      </View>
      <View class={`${COL.waiting} min-w-0`}>
        <If when={hint()} else={<Text class="text-[12px] text-fg-3">No commands</Text>}>
          {(h) => <AgentCommandLine hint={h()} onPress={props.page.onSelectCommands} class="w-full" />}
        </If>
      </View>
      <Text class={`${COL.tokens} text-[12px] text-foreground tabular-nums`}>
        {formatTokenCount(totalTokens(agent().token_usage))}
      </Text>
      <View class={`${COL.actions} flex-row items-center gap-1`}>
        <If
          when={flags().canResume}
          else={
            <Button
              icon="pause"
              label="Pause"
              size="sm"
              disabled={!flags().canPause || busy()}
              testID={`agents-page-pause-${agent().name}`}
              onPress={() => props.page.onControl(agent(), "pause")}
            />
          }
        >
          <Button
            icon="activity"
            label="Resume"
            size="sm"
            disabled={busy()}
            testID={`agents-page-resume-${agent().name}`}
            onPress={() => props.page.onControl(agent(), "resume")}
          />
        </If>
        <Button
          icon="square"
          label="Stop"
          size="sm"
          disabled={!flags().canStop || busy()}
          testID={`agents-page-stop-${agent().name}`}
          onPress={() => props.page.onControl(agent(), "stop")}
        />
        <IconButton
          icon="message"
          size="sm"
          variant="ghost"
          accessibilityLabel={`Send message to ${agent().name}`}
          testID={`agents-page-chat-${agent().name}`}
          onPress={() => props.page.onOpenAgent(agent())}
        />
        <If when={props.page.onRemove != null && canRemoveAgent(agent())}>
          <IconButton
            icon="trash"
            size="sm"
            variant="ghost"
            accessibilityLabel={`Remove ${agent().name}`}
            testID={`agents-page-remove-${agent().name}`}
            onPress={() => props.page.onRemove?.(agent())}
          />
        </If>
      </View>
    </View>
  );
}
