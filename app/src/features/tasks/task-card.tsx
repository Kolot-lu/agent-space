import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type {
  Agent,
  AgentId,
  ForgeLinkDto,
  Overlap,
  Task,
} from "../../generated";
import { Chip } from "../../ui";
import { prChipOf } from "./forge-links";
import {
  overlapChipCopy,
  showsOverlapChip,
  taskTitles,
} from "./overlap-chip";

export type TaskCardProps = {
  readonly task: Task;
  readonly agents: readonly Agent[];
  readonly selected?: boolean;
  readonly onSelect?: (task: Task) => void;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  readonly testID?: string;
  readonly overlaps?: readonly Overlap[];
  readonly tasks?: readonly Task[];
  /** Pull request opened for this task, shown as a chip with its CI state. */
  readonly pr?: ForgeLinkDto | null;
};

/**
 * Board card: title, role, assignee, optional summary; press selects the task.
 */
export function TaskCard(props: TaskCardProps) {
  const assignee = () => resolveAssignee(props.task.assignee, props.agents);
  const canSelectAssignee = () =>
    props.task.assignee != null && props.onSelectAssignee != null;
  const selected = () => props.selected === true;
  const chipClass = () =>
    selected()
      ? "rounded-(--radius-sm) bg-transparent px-1.5 h-[20px] items-center justify-center"
      : "rounded-(--radius-sm) bg-surface-3/80 px-1.5 h-[20px] items-center justify-center";
  const overlap = () => cardOverlap(props);
  return (
    <NshButton
      testID={props.testID}
      accessibilityLabel={props.task.title}
      selected={selected()}
      onPress={() => props.onSelect?.(props.task)}
      class={[
        "w-full rounded-(--radius) border px-2.5 py-2 gap-1.5 items-stretch",
        selected()
          ? "border-accent bg-accent-soft"
          : "border-border bg-card hover:bg-surface-2",
      ].join(" ")}
    >
      <Text class="text-[13px] leading-[17px] font-semibold text-foreground text-left">
        {props.task.title}
      </Text>
      <View class="flex-row flex-wrap gap-1">
        <Each of={taskRepoChips(props.task.spec.files)}>
          {(repo) => (
            <Chip
              label={repo()}
              icon="branch"
              testID={
                props.testID != null
                  ? `${props.testID}-repo-${repo()}`
                  : undefined
              }
            />
          )}
        </Each>
        <View class={chipClass()}>
          <Text class="text-[11px] text-muted-foreground">{props.task.role}</Text>
        </View>
        <If when={canSelectAssignee()}>
          <NshButton
            testID={
              props.testID != null ? `${props.testID}-assignee` : undefined
            }
            accessibilityLabel={`Assignee ${assignee()}`}
            onPress={() => {
              if (props.task.assignee != null) {
                props.onSelectAssignee?.(props.task.assignee);
              }
            }}
            class={`${chipClass()} hover:bg-surface-2`}
          >
            <Text class="text-[11px] text-muted-foreground">{assignee()}</Text>
          </NshButton>
        </If>
        <If when={!canSelectAssignee()}>
          <View class={chipClass()}>
            <Text class="text-[11px] text-muted-foreground">{assignee()}</Text>
          </View>
        </If>
      </View>
      <If when={props.task.summary != null && props.task.summary !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground text-left">
          {props.task.summary}
        </Text>
      </If>
      <If when={props.pr}>
        {(link) => (
          <Chip
            testID={props.testID != null ? `${props.testID}-pr` : undefined}
            label={prChipOf(link()).label}
            accessibilityLabel={prChipOf(link()).accessibilityLabel}
            icon="branch"
            tone={prChipOf(link()).tone}
            wrap
          />
        )}
      </If>
      <If when={overlap()}>
        {(copy) => (
          <Chip
            testID={
              props.testID != null ? `${props.testID}-overlap` : undefined
            }
            label={copy().text}
            accessibilityLabel={copy().accessibilityLabel}
            icon="warn"
            tone="warning"
            wrap
          />
        )}
      </If>
    </NshButton>
  );
}

function cardOverlap(props: TaskCardProps) {
  if (!showsOverlapChip(props.task.status)) {
    return null;
  }
  const overlaps = props.overlaps ?? [];
  const tasks = props.tasks ?? [];
  return overlapChipCopy(props.task.id, overlaps, taskTitles(tasks));
}

/** Repo chips from `repo:path` entries when a task touches named repositories. */
export function taskRepoChips(files: readonly string[]): string[] {
  const names: string[] = [];
  for (const file of files) {
    const colon = file.indexOf(":");
    if (colon <= 0) {
      continue;
    }
    const name = file.slice(0, colon);
    if (!names.includes(name)) {
      names.push(name);
    }
  }
  return names;
}

function resolveAssignee(
  assignee: AgentId | undefined,
  agents: readonly Agent[],
): string {
  if (assignee == null) {
    return "Unassigned";
  }
  return agents.find((a) => a.id === assignee)?.name ?? "Unassigned";
}
