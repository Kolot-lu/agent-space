import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type {
  Agent,
  AgentId,
  ForgeLinkDto,
  Overlap,
  Task,
} from "../../generated";
import { Chip, ProviderLogo, StatusDot } from "../../ui";
import { ASSIGNEE_STATE_LABEL, assigneeView, summaryLine, type AssigneeView } from "./task-board-model";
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
  const assignee = () => assigneeView(props.task, props.agents);
  const canSelectAssignee = () =>
    assignee().kind !== "unassigned" && props.onSelectAssignee != null;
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
            accessibilityLabel={assigneeLabel(assignee())}
            onPress={() => {
              if (props.task.assignee != null) {
                props.onSelectAssignee?.(props.task.assignee);
              }
            }}
            class={`${chipClass()} hover:bg-surface-2`}
          >
            <AssigneeChip view={assignee()} testID={props.testID} />
          </NshButton>
        </If>
        <If when={!canSelectAssignee()}>
          <View class={chipClass()}>
            <AssigneeChip view={assignee()} testID={props.testID} />
          </View>
        </If>
      </View>
      <If when={summaryLine(props.task.summary) !== ""}>
        <Text
          testID={props.testID != null ? `${props.testID}-summary` : undefined}
          class="text-[12px] leading-[16px] text-muted-foreground text-left"
        >
          {summaryLine(props.task.summary)}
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

function assigneeLabel(view: AssigneeView): string {
  return view.kind === "unassigned"
    ? "Unassigned"
    : `Assignee ${view.name}, ${ASSIGNEE_STATE_LABEL[view.kind]}`;
}

/** Provider logo, agent name and a state dot; "Unassigned" when nobody has the task. */
function AssigneeChip(props: { readonly view: AssigneeView; readonly testID?: string }) {
  const view = () => props.view;
  return (
    <View class="flex-row items-center gap-1">
      <If when={view().kind !== "unassigned" && (view() as { provider: string }).provider !== ""}>
        <ProviderLogo
          provider={(view() as { provider: string }).provider}
          size={16}
          displayName={(view() as { name: string }).name}
        />
      </If>
      <Text class="text-[11px] text-muted-foreground">
        {view().kind === "unassigned" ? "Unassigned" : (view() as { name: string }).name}
      </Text>
      <If when={view().kind !== "unassigned"}>
        <StatusDot
          testID={props.testID != null ? `${props.testID}-assignee-state` : undefined}
          toneClass={DOT_TONE[(view() as { kind: keyof typeof DOT_TONE }).kind]}
          accessibilityLabel={ASSIGNEE_STATE_LABEL[(view() as { kind: "working" }).kind]}
        />
      </If>
    </View>
  );
}

const DOT_TONE = {
  working: "bg-s-run",
  idle: "bg-s-idle",
  asleep: "bg-s-queue",
  removed: "bg-s-fail",
} as const;
