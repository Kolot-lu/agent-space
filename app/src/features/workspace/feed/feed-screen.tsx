import { Text, View, signal } from "nsh";
import {
  errorMessage,
  isBusyAgentStatus,
  pauseAgent,
  type DaemonClient,
} from "../../../api";
import type {
  Agent,
  PermissionMode,
  PermissionRequest,
  Project,
  Task,
  TaskId,
} from "../../../generated";
import {
  createPermissionModeChange,
  DEFAULT_PERMISSION_MODE,
  NeedsYouInbox,
  PermissionModeSelect,
  type AnswerPermissionFn,
} from "../../permissions";
import { Composer } from "../../../ui";
import {
  FeedOnboardEmpty,
  bindFeedOnboardOffer,
} from "../../changesets";
import { agentActionFlags } from "../agent-actions";
import { bindProjectAutonomy } from "../../autonomy";
import {
  AutonomyHeader,
  AutonomyStoppedBanner,
  FeedLoadError,
} from "./autonomy-header";
import { createFeedController } from "./feed-controller";
import { FeedProjectTokens } from "./feed-project-tokens";
import { FeedQuestionStack } from "./feed-question-stack";
import { FeedQuestionSummary } from "./feed-question-summary";
import { FeedStream } from "./feed-stream";

export type FeedScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  /** Coordinator agent when it exists; null until the first message starts it. */
  readonly coordinator: Agent | null;
  readonly agents: readonly Agent[];
  readonly tasks?: readonly Task[] | null;
  readonly pending: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly sending?: boolean;
  readonly sendError?: string | null;
  readonly onSend: (
    text: string,
    permissionMode?: PermissionMode,
  ) => void | Promise<void>;
  readonly onAnswer?: AnswerPermissionFn;
  readonly onSelectAgent?: (agentId: string) => void;
  readonly onOpenTask?: (taskId: TaskId) => void;
};

/**
 * Project Feed: reports, status lines, coordinator activity, autonomy, composer.
 */
export function FeedScreen(props: FeedScreenProps) {
  const draft = signal("");
  const optimistic = signal(false);
  const localError = signal<string | null>(null);
  const localMode = signal<PermissionMode>(DEFAULT_PERMISSION_MODE);
  const modeChange = createPermissionModeChange();
  const feed = createFeedController({
    client: () => props.client,
    project: () => props.project,
  });
  const highlightId = signal<string | null>(null);
  const autonomyOf = bindProjectAutonomy({
    client: () => props.client,
    projectId: () => props.project.id,
  });

  function selectedMode(): PermissionMode {
    return props.coordinator?.permission_mode ?? localMode();
  }

  function changeMode(mode: PermissionMode): void {
    const coord = props.coordinator;
    if (coord == null) {
      localMode.set(mode);
      modeChange.clearError();
      return;
    }
    void modeChange.apply(props.client, coord, mode);
  }

  async function submit(): Promise<void> {
    const text = draft().trim();
    if (text === "") {
      localError.set("Enter a message to send.");
      return;
    }
    localError.set(null);
    optimistic.set(true);
    try {
      const modeForSend =
        props.coordinator == null && localMode() !== DEFAULT_PERMISSION_MODE
          ? localMode()
          : undefined;
      await props.onSend(text, modeForSend);
      draft.set("");
    } catch (err) {
      localError.set(errorMessage(err));
    } finally {
      optimistic.set(false);
    }
  }

  const errorText = () => localError() ?? props.sendError ?? null;
  const isSending = () => optimistic() || props.sending === true;
  const coordinatorWorking = (): boolean => {
    const coord = props.coordinator;
    if (coord == null) {
      return false;
    }
    return (
      isBusyAgentStatus(coord.status) &&
      agentActionFlags(coord.status).canPause
    );
  };

  async function stopCoordinator(): Promise<void> {
    const coord = props.coordinator;
    if (coord == null) {
      return;
    }
    try {
      await pauseAgent(props.client, coord.id);
    } catch (err) {
      localError.set(errorMessage(err));
    }
  }

  const escalatedCount = (): number =>
    feed.questions().filter((question) => question.status === "escalated")
      .length;

  const showEmpty = (): boolean =>
    props.coordinator == null &&
    feed.entries().length === 0 &&
    escalatedCount() === 0;
  const offerOnboard = bindFeedOnboardOffer({
    client: () => props.client,
    project: () => props.project.id,
    empty: showEmpty,
  });

  const showStream = (): boolean =>
    props.coordinator != null || feed.entries().length > 0;

  const loadError = (): string | null =>
    feed.feedError() ?? autonomyOf()?.error() ?? null;

  return (
    <View testID="feed-root" class="flex-1 flex-row bg-background min-w-0">
      <View class="flex-1 min-w-0 min-h-0 flex flex-col">
        <View class="px-5 py-3 border-b border-border flex-none flex-row items-start gap-3">
          <View class="flex-1 min-w-0 gap-0.5">
            <Text
              testID="feed-title"
              class="text-[15px] leading-[20px] font-semibold text-foreground"
            >
              Feed
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              Coordinator
            </Text>
            <AutonomyHeader
              policy={autonomyOf()?.snapshot()?.policy ?? null}
              state={autonomyOf()?.snapshot()?.state ?? null}
              acting={autonomyOf()?.acting() === true}
              onPause={() => void autonomyOf()?.pause(props.client)}
            />
          </View>
          <PermissionModeSelect
            testID="feed-permission-mode"
            value={selectedMode()}
            onChange={(mode) => changeMode(mode)}
            disabled={isSending()}
            busy={modeChange.busy()}
            error={modeChange.error()}
          />
        </View>

        <AutonomyStoppedBanner
          state={autonomyOf()?.snapshot()?.state ?? null}
          acting={autonomyOf()?.acting() === true}
          onResume={() => void autonomyOf()?.resume(props.client)}
        />

        <FeedLoadError
          message={loadError()}
          onRetry={() => {
            void feed.loadAll();
            void autonomyOf()?.load(props.client);
          }}
        />

        <FeedQuestionStack
          questions={feed.questions()}
          client={props.client}
          agents={props.agents}
          tasks={props.tasks}
          highlightId={highlightId()}
        />

        <If when={showEmpty()}>
          <FeedOnboardEmpty
            client={props.client}
            project={props.project.id}
            offerOnboard={offerOnboard()}
          />
        </If>

        <If when={showStream()}>
          <FeedStream
            client={props.client}
            coordinatorId={props.coordinator?.id ?? null}
            pending={props.pending}
            entries={feed.entries()}
            reports={feed.reports()}
            agents={props.agents}
            tasks={props.tasks}
            hasMore={feed.hasMore()}
            loadingOlder={feed.loadingOlder()}
            onLoadOlder={() => void feed.loadOlder()}
            onOpenTask={props.onOpenTask}
            onOpenQuestion={(questionId) => highlightId.set(questionId)}
          />
        </If>

        <If when={isSending()}>
          <Text
            testID="feed-sending"
            class="px-5 pb-2 text-[12px] font-mono text-muted-foreground flex-none"
          >
            sending…
          </Text>
        </If>

        <If when={errorText() != null && errorText() !== ""}>
          <Text
            testID="feed-send-error"
            class="px-5 pb-2 text-[13px] text-destructive flex-none"
          >
            {errorText()}
          </Text>
        </If>

        <View class="px-5 py-3 border-t border-border flex-none">
          <Composer
            testID="feed-composer"
            sendTestID="feed-send"
            stopTestID="feed-composer-stop"
            value={draft()}
            onChange={(value) => draft.set(value)}
            onSend={() => void submit()}
            placeholder="Tell the coordinator what to change…"
            accessibilityLabel="Message the coordinator"
            targetName="coordinator"
            sending={isSending()}
            working={coordinatorWorking()}
            onStop={() => void stopCoordinator()}
          />
        </View>
      </View>

      <View
        testID="feed-needs-you"
        class="w-[300px] flex-none self-stretch border-l border-border bg-surface px-4 py-4"
      >
        <NeedsYouInbox
          requests={props.pending}
          agents={props.agents}
          answeringId={props.answeringId}
          answerError={props.answerError}
          onAnswer={props.onAnswer}
          onSelectAgent={props.onSelectAgent}
        />
        <FeedQuestionSummary questions={feed.questions()} />
        <FeedProjectTokens agents={props.agents} />
      </View>
    </View>
  );
}
