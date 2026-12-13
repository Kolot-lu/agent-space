import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { Agent, AgentId, Task } from "../../generated";

export type TaskCardProps = {
  readonly task: Task;
  readonly agents: readonly Agent[];
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  readonly testID?: string;
};

/**
 * Board card: title, role, assignee, optional summary.
 */
export function TaskCard(props: TaskCardProps) {
  const assignee = resolveAssignee(props.task.assignee, props.agents);
  const canSelect =
    props.task.assignee != null && props.onSelectAssignee != null;
  return (
    <View
      testID={props.testID}
      class="w-full rounded-(--radius) border border-border bg-card px-2.5 py-2 gap-1.5"
    >
      <Text class="text-[13px] leading-[17px] font-semibold text-foreground">
        {props.task.title}
      </Text>
      <View class="flex-row flex-wrap gap-1">
        <View class="rounded-(--radius-sm) bg-surface-3 px-1.5 h-[20px] items-center justify-center">
          <Text class="text-[11px] text-muted-foreground">{props.task.role}</Text>
        </View>
        <If when={canSelect}>
          <NshButton
            testID={
              props.testID != null
                ? `${props.testID}-assignee`
                : undefined
            }
            accessibilityLabel={`Assignee ${assignee}`}
            onPress={() => {
              if (props.task.assignee != null) {
                props.onSelectAssignee?.(props.task.assignee);
              }
            }}
            class="rounded-(--radius-sm) bg-surface-3 px-1.5 h-[20px] items-center justify-center hover:bg-surface-2"
          >
            <Text class="text-[11px] text-muted-foreground">{assignee}</Text>
          </NshButton>
        </If>
        <If when={!canSelect}>
          <View class="rounded-(--radius-sm) bg-surface-3 px-1.5 h-[20px] items-center justify-center">
            <Text class="text-[11px] text-muted-foreground">{assignee}</Text>
          </View>
        </If>
      </View>
      <If when={props.task.summary != null && props.task.summary !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {props.task.summary}
        </Text>
      </If>
    </View>
  );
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
