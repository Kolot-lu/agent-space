import { Text, View, cleanup, effect, keymap, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  Agent,
  AgentId,
  ApproveOutcome,
  ReviewTarget,
  Task,
  TaskStatus,
  TaskSpec,
} from "../../generated";
import {
  Badge,
  Chip,
  IconButton,
  Tabs,
  type StatusKind,
  type TabItem,
} from "../../ui";
import {
  loadReviewIfNeeded,
  runApprove,
  runSendBack,
  type DetailTab,
} from "./task-detail-actions";
import { TaskDetailCheckpointHost } from "./task-detail-checkpoint-host";
import { TaskDetailContextHost } from "./task-detail-context-host";
import { TaskDetailTimelineHost } from "./task-detail-timeline-host";
import { taskFingerprint } from "./task-fingerprint";
import { TaskDetailReport } from "./task-detail-report";
import { TaskDetailReview } from "./task-detail-review";
import { TaskDetailSpec } from "./task-detail-spec";
import { taskStatusKind, taskStatusLabel } from "./task-status-kind";

export type TaskDetailProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents?: readonly Agent[];
  readonly agentName?: string;
  readonly repoName?: string;
  readonly onClose: () => void;
  readonly onOpenRules?: () => void;
  readonly onOpenAgent?: (agentId: AgentId) => void;
};

const TAB_ITEMS: readonly TabItem[] = [
  { value: "spec", label: "Spec" },
  { value: "context", label: "Context at start" },
  { value: "report", label: "Report" },
  { value: "review", label: "Review" },
  { value: "checkpoints", label: "Checkpoints" },
  { value: "timeline", label: "Timeline" },
];

/**
 * Right-hand task detail: header, tabs, Spec / Context / Report / Review / Checkpoints / Timeline.
 */
export function TaskDetail(props: TaskDetailProps) {
  const tab = signal<DetailTab>("spec");
  const reviewTarget = signal<ReviewTarget | null>(null);
  const reviewLoading = signal(false);
  const reviewError = signal<string | null>(null);
  const loadedFingerprint = signal<string | null>(null);
  const outcome = signal<ApproveOutcome | null>(null);
  const comment = signal("");
  const busy = signal(false);
  const sendError = signal<string | null>(null);
  const actionError = signal<string | null>(null);
  const liveTaskStatus = signal<TaskStatus>(props.task.status);
  const liveStatus = signal<StatusKind>(taskStatusKind(props.task.status));
  const liveStatusLabel = signal(taskStatusLabel(props.task.status));
  const liveTitle = signal(props.task.title);
  const liveRole = signal(props.task.role);
  const liveSummary = signal<string | undefined>(props.task.summary);
  const liveSpec = signal<TaskSpec>(props.task.spec);
  const liveFingerprint = signal(taskFingerprint(props.task));
  let boundId: string | null = null;
  const reviewSignals = {
    tab,
    reviewTarget,
    reviewLoading,
    reviewError,
    loadedFingerprint,
  };

  const unbind = keymap.bind({
    escape: () => props.onClose(),
  });
  cleanup(unbind);

  function refetchReview(force: boolean): Promise<void> {
    const task = props.task;
    return loadReviewIfNeeded(props.client, task, reviewSignals, {
      force,
      fingerprint: taskFingerprint(task),
    });
  }

  effect(() => {
    const task = props.task;
    const print = taskFingerprint(task);
    // The review load decides from these; reading them keeps the effect subscribed.
    tab();
    loadedFingerprint();
    reviewTarget();
    // Writes land after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      liveTaskStatus.set(task.status);
      liveStatus.set(taskStatusKind(task.status));
      liveStatusLabel.set(taskStatusLabel(task.status));
      liveTitle.set(task.title);
      liveRole.set(task.role);
      liveSummary.set(task.summary);
      liveSpec.set(task.spec);
      liveFingerprint.set(print);
      if (boundId !== task.id) {
        boundId = task.id;
        tab.set(task.status.type === "review" ? "review" : "spec");
        reviewTarget.set(null);
        reviewError.set(null);
        loadedFingerprint.set(null);
        outcome.set(null);
        comment.set("");
        busy.set(false);
        sendError.set(null);
        actionError.set(null);
      } else if (loadedFingerprint() != null && loadedFingerprint() !== print) {
        loadedFingerprint.set(null);
      }
      void loadReviewIfNeeded(props.client, task, reviewSignals, {
        fingerprint: print,
      });
    });
  });

  const repoLabel = (): string | undefined => {
    if (props.repoName != null && props.repoName !== "") {
      return props.repoName;
    }
    const target = reviewTarget();
    if (target?.type !== "worktrees" || target.repos.length === 0) {
      return undefined;
    }
    return target.repos[0]?.repo_name;
  };

  const agentLabel = (): string => {
    if (props.agentName != null && props.agentName !== "") {
      return props.agentName;
    }
    return liveRole();
  };

  return (
    <View
      testID="task-detail"
      accessibilityLabel="Task detail"
      class="flex-1 w-full min-h-0 border-l border-line-2 bg-surface flex-col"
    >
      <View class="px-4 pt-3.5 gap-2 flex-none">
        <View class="flex-row items-center gap-2">
          <Badge
            testID="task-detail-status"
            status={liveStatus()}
            label={liveStatusLabel()}
          />
          <View class="flex-1" />
          <IconButton
            testID="task-detail-close"
            icon="x"
            variant="ghost"
            size="sm"
            accessibilityLabel="Close task detail"
            onPress={props.onClose}
          />
        </View>
        <Text
          testID="task-detail-title"
          class="text-[15px] leading-[20px] font-semibold text-foreground"
        >
          {liveTitle()}
        </Text>
        <View class="flex-row gap-1.5 flex-wrap">
          <Chip testID="task-detail-role" label={liveRole()} />
          <If when={repoLabel() != null && repoLabel() !== ""}>
            <Chip
              testID="task-detail-repo"
              icon="branch"
              label={`repo ${repoLabel()}`}
            />
          </If>
        </View>
        <Tabs
          testID="task-detail-tabs"
          items={TAB_ITEMS}
          value={tab()}
          onChange={(value) => {
            tab.set(value as DetailTab);
            void refetchReview(false);
          }}
          accessibilityLabel="Task detail tabs"
          class="mt-1"
        />
      </View>
      <View class="flex-1 min-h-0 px-4 pt-3.5 pb-5">
        <If when={tab() === "spec"}>
          <TaskDetailSpec spec={liveSpec()} />
        </If>
        <If when={tab() === "context"}>
          <TaskDetailContextHost
            task={props.task}
            client={props.client}
            agents={props.agents ?? []}
            active={tab() === "context"}
            onOpenRules={() => props.onOpenRules?.()}
          />
        </If>
        <If when={tab() === "report"}>
          <TaskDetailReport summary={liveSummary()} role={liveRole()} />
        </If>
        <If when={tab() === "review"}>
          <TaskDetailReview
            status={liveTaskStatus()}
            loading={reviewLoading()}
            error={reviewError()}
            target={reviewTarget()}
            outcome={outcome()}
            comment={comment()}
            onCommentChange={(value) => {
              comment.set(value);
              sendError.set(null);
            }}
            onApprove={() =>
              void runApprove(
                props.client,
                props.task,
                { outcome, busy, actionError },
                () => refetchReview(true),
              )
            }
            onSendBack={() =>
              void runSendBack(
                props.client,
                props.task,
                {
                  comment,
                  busy,
                  sendError,
                  actionError,
                  outcome,
                },
                () => refetchReview(true),
              )
            }
            busy={busy()}
            sendError={sendError()}
            actionError={actionError()}
            client={props.client}
            project={props.task.project_id}
            task={props.task.id}
          />
        </If>
        <If when={tab() === "checkpoints"}>
          <TaskDetailCheckpointHost
            task={props.task}
            client={props.client}
            agentName={agentLabel()}
            active={tab() === "checkpoints"}
            fingerprint={liveFingerprint()}
            status={liveTaskStatus()}
          />
        </If>
        <If when={tab() === "timeline"}>
          <TaskDetailTimelineHost
            task={props.task}
            client={props.client}
            active={tab() === "timeline"}
            fingerprint={liveFingerprint()}
            agents={props.agents}
            onOpenAgent={props.onOpenAgent}
          />
        </If>
      </View>
    </View>
  );
}
