import { Text, View } from "nsh";
import type { Agent, CommandRun } from "../../generated";
import {
  exitPill,
  formatArgv,
  formatProgressShort,
  formatRunDuration,
  type CommandsStore,
} from "../commands";
import { Button, EmptyState, ExitPill, Icon, Panel } from "../../ui";
import { agentRuns } from "./agents-page-model";

export type AgentCommandsPanelProps = {
  readonly agent: Agent;
  readonly commandsStore?: CommandsStore;
  readonly onOpenAgent: (agent: Agent) => void;
  readonly onSelectCommands?: () => void;
};

/**
 * Commands of the selected agent on the Agents page (design `Agents` → "Commands · <agent>").
 */
export function AgentCommandsPanel(props: AgentCommandsPanelProps) {
  const runs = (): CommandRun[] => agentRuns(props.commandsStore?.runs() ?? [], props.agent.id);
  return (
    <Panel testID="agents-page-commands" class="overflow-hidden">
      <View class="flex-row flex-wrap items-center gap-2.5 px-3 py-2.5 border-b border-border">
        <Icon name="terminal" size={14} color="fg-2" decorative />
        <Text class="text-[14px] font-semibold text-foreground">
          {`Commands · ${props.agent.name}`}
        </Text>
        <Text class="flex-1 min-w-[160px] text-[12px] text-fg-3">
          Running, queued and recent commands this agent started.
        </Text>
        <If when={props.onSelectCommands != null}>
          <Button
            label="All commands"
            size="sm"
            variant="ghost"
            testID="agents-page-all-commands"
            onPress={props.onSelectCommands}
          />
        </If>
        <Button
          label="Open agent"
          size="sm"
          testID="agents-page-open-agent"
          onPress={() => props.onOpenAgent(props.agent)}
        />
      </View>
      <If
        when={runs().length > 0}
        else={
          <EmptyState
            testID="agents-page-commands-empty"
            title="No commands"
            description="Commands this agent runs or queues show here."
            class="py-6"
          />
        }
      >
        <Each of={runs()} key={(run: CommandRun) => run.id}>
          {(run) => <CommandLine run={run()} />}
        </Each>
      </If>
    </Panel>
  );
}

function CommandLine(props: { readonly run: CommandRun }) {
  const pill = () => exitPill(props.run.status);
  const state = (): string => {
    const status = props.run.status;
    if (status.type === "queued") {
      return `queued #${status.position}`;
    }
    if (status.type === "running") {
      const progress = formatProgressShort(props.run.progress);
      return progress == null ? "running" : `running · ${progress}`;
    }
    return "";
  };
  return (
    <View
      testID={`agents-page-command-${props.run.id}`}
      class="flex-row items-center gap-3 px-3 py-2 border-b border-border min-w-0"
    >
      <Text class="flex-1 min-w-0 font-mono text-[12px] font-medium text-foreground truncate">
        {formatArgv(props.run.argv)}
      </Text>
      <If when={pill()} else={<Text class="text-[12px] text-fg-2 tabular-nums">{state()}</Text>}>
        {(view) => <ExitPill kind={view().kind} label={view().label} />}
      </If>
      <Text class="w-[72px] text-right text-[12px] text-fg-3 tabular-nums">
        {formatRunDuration(props.run)}
      </Text>
    </View>
  );
}
