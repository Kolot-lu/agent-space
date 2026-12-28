import {
  Text,
  View,
  cleanup,
  computed,
  keymap,
  linkedSignal,
  signal,
  untracked,
} from "nsh";
import type { DaemonClient } from "../../api";
import type {
  Agent,
  AgentId,
  ApproveOutcome,
  ReviewTarget,
  Task,
  TaskId,
  TaskStatus,
  TaskSpec,
} from "../../generated";
import {
  Badge,
  Button,
  Chip,
  IconButton,
  Tabs,
  type StatusKind,
  type TabItem,
  loadWhen,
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
import { TaskDecisions } from "./task-decisions";
import { TaskLinks } from "./task-links";
import { TaskCancelDialog } from "./task-cancel-dialog";
import { TaskCancelledNotice } from "./task-cancelled-notice";
import { TaskEditForm } from "./task-edit-form";
import { TaskHistory } from "./task-history";

export type TaskDetailProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly agents?: readonly Agent[];
  readonly agentName?: string;
  readonly repoName?: string;
  readonly onClose: () => void;
  readonly onOpenRules?: () => void;
  readonly onOpenAgent?: (agentId: AgentId) => void;
  /** The project's tasks, for the links. */
  readonly tasks?: readonly Task[];
  readonly onSelectTask?: (task: TaskId) => void;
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
  // State that belongs to one task starts over when another task is shown.
  const taskId = computed(() => props.task.id);
  const perTask = <T,>(initial: () => T) =>
    linkedSignal<T>(() => {
      taskId();
      return untracked(initial);
    });
  const tab = perTask<DetailTab>(() =>
    props.task.status.type === "review" ? "review" : "spec",
  );
  const reviewTarget = perTask<ReviewTarget | null>(() => null);
  const reviewLoading = signal(false);
  const reviewError = perTask<string | null>(() => null);
  const mayInclude = perTask<readonly string[]>(() => []);
  const loadedFingerprint = perTask<string | null>(() => null);
  const outcome = perTask<ApproveOutcome | null>(() => null);
  const comment = perTask(() => "");
  const busy = perTask(() => false);
  const sendError = perTask<string | null>(() => null);
  const actionError = perTask<string | null>(() => null);
  const liveTaskStatus = computed<TaskStatus>(() => props.task.status);
  const liveStatus = computed<StatusKind>(() => taskStatusKind(props.task.status));
  const liveStatusLabel = computed(() => taskStatusLabel(props.task.status));
  const liveTitle = computed(() => props.task.title);
  const liveRole = computed(() => props.task.role);
  const liveSummary = computed(() => props.task.summary);
  const liveSpec = computed<TaskSpec>(() => props.task.spec);
  const liveFingerprint = computed(() => taskFingerprint(props.task));
  const reviewSignals = {
    tab,
    reviewTarget,
    reviewLoading,
    reviewError,
    mayInclude,
    loadedFingerprint,
  };

  const editing = perTask(() => false);
  const cancelling = perTask(() => false);
  // A done or cancelled task is closed: its text and its end stay as they are.
  const changeable = () =>
    props.task.status.type !== "done" && props.task.status.type !== "cancelled";

  const unbind = keymap.bind({
    escape: () => {
      // The dialog closes itself; the first Escape in the form only leaves the form.
      if (editing()) {
        editing.set(false);
      } else if (!cancelling()) {
        props.onClose();
      }
    },
  });
  cleanup(unbind);

  function refetchReview(force: boolean): Promise<void> {
    const task = props.task;
    return loadReviewIfNeeded(props.client, task, reviewSignals, {
      force,
      fingerprint: taskFingerprint(task),
    });
  }

  // Loads (or drops) the review whenever the task, the tab or what is loaded changes.
  loadWhen(
    () => ({
      task: props.task,
      print: liveFingerprint(),
      tab: tab(),
      loaded: loadedFingerprint(),
      target: reviewTarget(),
    }),
    ({ task, print }) =>
      loadReviewIfNeeded(props.client, task, reviewSignals, {
        fingerprint: print,
      }),
  );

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
          <If when={changeable() && !editing()}>
            <Button label="Edit" size="sm" testID="task-edit" onPress={() => editing.set(true)} />
            <Button
              label="Cancel task"
              size="sm"
              variant="dangerOutline"
              testID="task-cancel-open"
              onPress={() => cancelling.set(true)}
            />
          </If>
          <IconButton
            testID="task-detail-close"
            icon="x"
            variant="ghost"
            size="sm"
            accessibilityLabel="Close task detail"
            onPress={props.onClose}
          />
        </View>
        <If when={!editing()}>
          <Text
            testID="task-detail-title"
            class="text-[15px] leading-[20px] font-semibold text-foreground"
          >
            {liveTitle()}
          </Text>
        </If>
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
        <If when={props.task.status.type === "review" && props.task.text_changed_after_hand_in === true}>
          <Text testID="task-text-changed" class="text-[12px] leading-[16px] text-s-wait">
            Text changed after the hand-in: the work was made for the old text.
          </Text>
        </If>
        <If when={props.task.status.type === "cancelled"}>
          <TaskCancelledNotice task={props.task} client={props.client} agents={props.agents ?? []} />
        </If>
        <Tabs
          testID="task-detail-tabs"
          items={TAB_ITEMS}
          value={tab()}
          onChange={(value) => {
            tab.set(value as DetailTab);
            void refetchReview(false);
          }}
          accessibilityLabel="Task detail tabs"
          class={editing() ? "hidden" : "mt-1"}
        />
      </View>
      <If when={editing()}>
        <View class="flex-1 min-h-0 px-4 pt-3.5 pb-5">
          <TaskEditForm task={props.task} client={props.client} onClose={() => editing.set(false)} />
        </View>
      </If>
      <View class={editing() ? "hidden" : "flex-1 min-h-0 px-4 pt-3.5 pb-5"}>
        <If when={tab() === "spec"}>
          <TaskDetailSpec
            spec={liveSpec()}
            afterDescription={
              // Keyed by task: what is typed or failed belongs to one task.
              <Each of={[props.task.id]} key={(id: TaskId) => id}>
                {() => (
                  <View class="gap-3.5">
                    <TaskDecisions task={props.task} client={props.client} agents={props.agents ?? []} />
                    <TaskLinks
                      task={props.task}
                      client={props.client}
                      tasks={props.tasks ?? []}
                      onSelectTask={props.onSelectTask}
                    />
                  </View>
                )}
              </Each>
            }
          >
            <TaskHistory edits={props.task.edits ?? []} agents={props.agents ?? []} />
          </TaskDetailSpec>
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
            mayInclude={mayInclude()}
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
      <If when={cancelling()}>
        <TaskCancelDialog
          task={props.task}
          client={props.client}
          onClose={() => cancelling.set(false)}
        />
      </If>
    </View>
  );
}
