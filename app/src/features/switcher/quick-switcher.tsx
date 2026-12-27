import type { JSX } from "nsh";
import { Text, View, signal } from "nsh";
import type { CommandEntry, CommandItem } from "nsh/base";
import type { Agent, Task } from "../../generated";
import { CommandPalette, AgentStateIcon, Icon, type IconName } from "../../ui";
import { mapAgentStatus, type AgentFacts } from "../workspace/agent-status";
import {
  buildSwitcherItems,
  filterSwitcherItems,
  parseSwitcherCommandId,
  switcherCommandId,
  type SwitcherItem,
  type SwitcherScreenId,
} from "./switcher-items";

const SCREEN_ICONS: Record<SwitcherScreenId, IconName> = {
  feed: "feed",
  tasks: "kanban",
  messages: "message",
  settings: "sliders",
};

export type QuickSwitcherProps = {
  readonly open: boolean;
  readonly agents: readonly Agent[];
  readonly tasks: readonly Task[];
  readonly onOpenChange: (open: boolean) => void;
  readonly onSelectScreen: (id: SwitcherScreenId) => void;
  readonly onSelectAgent: (agent: Agent) => void;
  readonly onSelectTask: () => void;
  readonly onNewAgent?: () => void;
  readonly factsFor?: (agent: Agent["id"]) => AgentFacts;
};

/**
 * Cmd/Ctrl+K overlay: screens, agents and tasks.
 */
export function QuickSwitcher(props: QuickSwitcherProps) {
  const query = signal("");

  function items(): SwitcherItem[] {
    return filterSwitcherItems(
      buildSwitcherItems(props.agents, props.tasks),
      query(),
    );
  }

  function commandItems(): CommandItem[] {
    return items().map((item) => ({
      id: switcherCommandId(item),
      label: item.label,
      group: item.group,
      keywords: [...item.keywords],
      shortcut: item.kind === "agent" ? item.shortcut : undefined,
    }));
  }

  function byCommandId(id: string): SwitcherItem | null {
    return items().find((item) => switcherCommandId(item) === id) ?? null;
  }

  function handleSelect(commandId: string): void {
    const target = parseSwitcherCommandId(commandId);
    props.onOpenChange(false);
    query.set("");
    if (target == null) {
      return;
    }
    if (target.kind === "screen") {
      props.onSelectScreen(target.id);
      return;
    }
    if (target.kind === "action") {
      if (target.id === "new-agent") {
        props.onNewAgent?.();
      }
      return;
    }
    if (target.kind === "task") {
      props.onSelectTask();
      return;
    }
    const agent = props.agents.find((a) => a.id === target.id);
    if (agent != null) {
      props.onSelectAgent(agent);
    }
  }

  return (
    <CommandPalette
      open={props.open}
      items={commandItems()}
      query={query()}
      filterable={false}
      placeholder="Jump to agent, task or screen…"
      accessibilityLabel="Quick switcher"
      searchAccessibilityLabel="Search screens, agents and tasks"
      testID="quick-switcher"
      onQueryChange={(next) => query.set(next)}
      onOpenChange={(open) => {
        if (!open) {
          query.set("");
        }
        props.onOpenChange(open);
      }}
      onSelect={handleSelect}
      onCancel={() => {
        query.set("");
        props.onOpenChange(false);
      }}
      renderItem={(entry) => renderSwitcherRow(entry, byCommandId(entry.id), props.factsFor)}
    />
  );
}

function renderSwitcherRow(
  entry: CommandEntry,
  item: SwitcherItem | null,
  factsFor: QuickSwitcherProps["factsFor"],
): JSX.Element {
  if (item?.kind === "agent") {
    const status = () => mapAgentStatus(item.status, null, factsFor?.(item.id as Agent["id"]));
    return (
      <View class="flex-1 flex-row items-center gap-2 min-w-0">
        <AgentStateIcon kind={status().kind} tooltip={status().tooltip} />
        <Text class="flex-1 min-w-0 font-mono text-[12px] text-foreground truncate">
          {item.label}
        </Text>
        <Text class="text-[12px] text-muted-foreground flex-none">
          {item.role}
        </Text>
        <If when={entry.shortcutLabel != null && entry.shortcutLabel !== ""}>
          <Text class="text-[11px] text-fg-3 flex-none tabular-nums">
            {entry.shortcutLabel}
          </Text>
        </If>
      </View>
    );
  }
  if (item?.kind === "task") {
    return (
      <View class="flex-1 flex-row items-center gap-2 min-w-0">
        <Icon name="kanban" size={14} color="muted-foreground" decorative />
        <Text class="flex-1 min-w-0 text-[13px] text-foreground truncate">
          {item.label}
        </Text>
        <Text class="text-[12px] text-muted-foreground flex-none">
          {item.statusLabel}
        </Text>
      </View>
    );
  }
  const screenIcon = switcherScreenIcon(item);
  return (
    <View class="flex-1 flex-row items-center gap-2 min-w-0">
      <If when={screenIcon}>
        {(name) => <Icon name={name()} size={14} color="muted-foreground" decorative />}
      </If>
      <Text class="flex-1 min-w-0 text-[13px] text-foreground truncate">
        {entry.label}
      </Text>
    </View>
  );
}

function switcherScreenIcon(item: SwitcherItem | null): IconName | null {
  if (item?.kind === "action") {
    return "plus";
  }
  if (item?.kind === "screen") {
    return SCREEN_ICONS[item.id];
  }
  return null;
}
