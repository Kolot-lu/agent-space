import { View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, AgentId, Task, TaskId } from "../../generated";
import { TaskDetail } from "./task-detail";

export type TasksDetailPaneProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents: readonly Agent[];
  readonly onClose: () => void;
  readonly onSelectAssignee?: (agentId: AgentId) => void;
  readonly onOpenRules?: () => void;
  readonly tasks?: readonly Task[];
  readonly onSelectTask?: (task: TaskId) => void;
};

function assigneeName(
  assignee: AgentId | undefined,
  agents: readonly Agent[],
): string | undefined {
  if (assignee == null) {
    return undefined;
  }
  return agents.find((agent) => agent.id === assignee)?.name;
}

/**
 * Right-hand task detail used by the Board and Merge queue views.
 */
export function TasksDetailPane(props: TasksDetailPaneProps) {
  return (
    <View
      style={{
        flexGrow: 0,
        flexShrink: 0,
        flexBasis: 420,
        width: 420,
        alignSelf: "stretch",
      }}
    >
      <TaskDetail
        task={props.task}
        client={props.client}
        agents={props.agents}
        agentName={assigneeName(props.task.assignee, props.agents)}
        onClose={props.onClose}
        onOpenRules={props.onOpenRules}
        onOpenAgent={props.onSelectAssignee}
        tasks={props.tasks}
        onSelectTask={props.onSelectTask}
      />
    </View>
  );
}
