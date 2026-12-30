import { Text, View, computed, effect, linkedSignal, signal, untracked } from "nsh";
import {
  errorMessage,
  isBusyAgentStatus,
  watchLink,
  pauseAgent,
  resumeAgent,
  type DaemonClient,
} from "../../../api";
import type {
  Agent,
  AttachmentId,
  PermissionMode,
  PermissionRequest,
  Project,
  PromptDelivery,
  ProviderInfo,
  QuestionDto,
  Task,
  TaskId,
} from "../../../generated";
import {
  createQuestionDialog,
  createUserQuestions,
  QuestionDialog,
  type QuestionDialogController,
} from "../../questions";
import {
  DEFAULT_PERMISSION_MODE,
  NeedsYouInbox,
  type AnswerPermissionFn,
} from "../../permissions";
import {
  FeedOnboardEmpty,
  bindFeedOnboardOffer,
} from "../../changesets";
import { agentActionFlags } from "../agent-actions";
import type { PickChatFilesFn } from "../pick-chat-files";
import { AutonomyStoppedBanner, bindProjectAutonomy } from "../../autonomy";
import { PreviewPanel, createPreviewStore, type PreviewPanelProps } from "../../preview";
import { FeedLoadError } from "./feed-load-error";
import { createFeedController } from "./feed-controller";
import { FeedProjectTokens } from "./feed-project-tokens";
import { ComposerToolbar } from "../composer-toolbar";
import { coordinatorConversation } from "../conversation";
import { FeedComposer, FeedDropHost } from "./feed-composer";
import { waitingReplyTexts } from "../waiting-reply";
import { FeedStream } from "./feed-stream";

export type FeedScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  /** Coordinator agent when it exists; null until the first message starts it. */
  readonly coordinator: Agent | null;
  readonly agents: readonly Agent[];
  /** False until the agents of the project were read; the Feed is not called empty before. */
  readonly agentsLoaded?: boolean;
  /** Why nothing can be sent right now: the device is not connected. */
  readonly offline?: string | null;
  readonly providers?: readonly ProviderInfo[];
  readonly tasks?: readonly Task[] | null;
  readonly pending: readonly PermissionRequest[];
  /** Questions for the user when the caller reads them already; otherwise the Feed does. */
  readonly questions?: () => readonly QuestionDto[];
  /** A question to point out in "Needs you" (a pressed notification). */
  readonly highlightQuestionId?: string | null;
  /** The answer dialog of the screen around the Feed; without one the Feed has its own. */
  readonly questionDialog?: QuestionDialogController;
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly sendError?: string | null;
  readonly onSend: (
    text: string,
    permissionMode?: PermissionMode,
    attachments?: readonly AttachmentId[],
  ) => void | Promise<PromptDelivery | void>;
  readonly pickFiles?: PickChatFilesFn;
  readonly onAnswer?: AnswerPermissionFn;
  readonly onSelectAgent?: (agentId: string) => void;
  readonly onOpenTask?: (taskId: TaskId) => void;
  /** Device facts and hooks for the coordinator's Preview block. */
  readonly preview?: Pick<
    PreviewPanelProps,
    "deviceName" | "viewOnly" | "forwards" | "onOpenUrl" | "onCopyText"
  >;
};

/**
 * Project Feed: reports, status lines, coordinator activity, composer.
 */
export function FeedScreen(props: FeedScreenProps) {
  const localError = signal<string | null>(null);
  const localMode = signal<PermissionMode>(DEFAULT_PERMISSION_MODE);
  const feed = createFeedController({
    client: () => props.client,
    project: () => props.project,
  });
  const link = watchLink(() => props.client);
  effect(() => {
    if (link.returns() > 0) {
      // After this run: the effect must not write signals itself.
      queueMicrotask(() => {
        localError.set(null);
        void untracked(() => feed.loadAll(true));
      });
    }
  });
  // The latest of a click in the history and a pressed notification.
  const highlightId = linkedSignal<string | null>(() => props.highlightQuestionId ?? null);
  const questions =
    props.questions ??
    createUserQuestions({ client: () => props.client, projectId: () => props.project.id });
  const ownDialog = props.questionDialog == null ? createQuestionDialog() : null;
  const questionDialog = (): QuestionDialogController => ownDialog ?? props.questionDialog!;
  // A question shown in "Needs you" is not repeated as a line of the history.
  const entries = computed(() => {
    const open = new Set(questions().map((question) => question.id));
    return feed
      .entries()
      .filter((entry) => entry.kind.kind !== "question" || !open.has(entry.kind.question));
  });
  const coordinatorId = computed(() => props.coordinator?.id ?? null);
  // Servers the coordinator started and its screenshots: watched while it exists, shown when any.
  const previewStore = computed(() => {
    const client = props.client;
    return untracked(() => createPreviewStore(client));
  });
  effect(() => {
    const store = previewStore();
    const agent = coordinatorId();
    if (agent == null) {
      return;
    }
    untracked(() => void store.show(agent));
    return () => store.hide();
  });
  let dropPaths: ((paths: readonly string[]) => Promise<void>) | null = null;
  const autonomyOf = bindProjectAutonomy({
    client: () => props.client,
    projectId: () => props.project.id,
  });

  const conversation = () => coordinatorConversation(props.client, props.project.id);

  async function submit(
    raw: string,
    attachments: readonly AttachmentId[],
  ): Promise<PromptDelivery | void> {
    localError.set(null);
    const modeForSend =
      props.coordinator == null && localMode() !== DEFAULT_PERMISSION_MODE
        ? localMode()
        : undefined;
    return props.onSend(raw.trim(), modeForSend, attachments);
  }

  // While the link is down the banner says so; what failed because of it is not repeated.
  const errorText = () => (link.up() ? (conversation().error() ?? localError() ?? props.sendError ?? null) : null);
  const isSending = () => conversation().sending() != null;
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

  const resuming = signal(false);

  async function resumeCoordinator(): Promise<void> {
    const coord = props.coordinator;
    if (coord == null) {
      return;
    }
    localError.set(null);
    resuming.set(true);
    try {
      await resumeAgent(props.client, coord.id);
    } catch (err) {
      localError.set(errorMessage(err));
    } finally {
      resuming.set(false);
    }
  }

  const showEmpty = (): boolean =>
    props.coordinator == null &&
    props.agentsLoaded !== false &&
    feed.loaded() &&
    feed.entries().length === 0 &&
    questions().length === 0;
  const offerOnboard = bindFeedOnboardOffer({
    client: () => props.client,
    project: () => props.project.id,
    empty: showEmpty,
  });

  const showStream = (): boolean =>
    props.coordinator != null || feed.entries().length > 0;

  const loadError = (): string | null =>
    link.up() ? (feed.feedError() ?? autonomyOf()?.error() ?? null) : null;

  return (
    <View testID="feed-root" class="flex-1 flex-row bg-background min-w-0">
      <FeedDropHost
        enabled={true}
        onDropPaths={(paths) => {
          void dropPaths?.(paths);
        }}
      >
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
          </View>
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
            coordinatorId={coordinatorId()}
            pending={props.pending}
            entries={entries()}
            reports={feed.reports()}
            agents={props.agents}
            tasks={props.tasks}
            hasMore={feed.hasMore()}
            loadingOlder={feed.loadingOlder()}
            onLoadOlder={() => void feed.loadOlder()}
            waitingReplies={waitingReplyTexts(questions())}
            onOpenTask={props.onOpenTask}
            onOpenQuestion={(questionId) => {
              highlightId.set(questionId);
              questionDialog().open(questionId);
            }}
          />
        </If>

        <FeedComposer
          client={props.client}
          projectId={props.project.id}
          conversation={conversation()}
          onSend={(text, attachments) => submit(text, attachments)}
          sendBlocked={props.offline}
          working={coordinatorWorking()}
          queueAgentId={coordinatorId()}
          onStop={() => void stopCoordinator()}
          pickFiles={props.pickFiles}
          errorText={errorText()}
          coordinator={props.coordinator}
          startDisabled={resuming() || isSending() || props.offline != null}
          onStart={() => void resumeCoordinator()}
          onBindDrop={(add) => {
            dropPaths = add;
          }}
          agents={props.agents}
          toolbar={
            <ComposerToolbar
              agent={props.coordinator ?? undefined}
              projectId={props.project.id}
              client={props.client}
              providers={props.providers}
              disabled={isSending()}
              pendingMode={localMode()}
              onPendingMode={(mode) => localMode.set(mode)}
            />
          }
        />
      </View>
      </FeedDropHost>

      <View
        testID="feed-needs-you"
        class="w-[300px] flex-none self-stretch border-l border-border bg-surface px-4 py-4"
      >
        <NeedsYouInbox
          requests={props.pending}
          questions={questions()}
          client={props.client}
          tasks={props.tasks}
          highlightQuestionId={highlightId()}
          onAnswerQuestion={(questionId) => questionDialog().open(questionId)}
          agents={props.agents}
          answeringId={props.answeringId}
          answerError={props.answerError}
          onAnswer={props.onAnswer}
          onSelectAgent={props.onSelectAgent}
        />
        <If when={coordinatorId() != null && (previewStore().servers().some((server) => server.state === "up") || previewStore().shots().length > 0)}>
          <View testID="feed-preview" class="pt-4 gap-2">
            <Text class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">Preview</Text>
            <PreviewPanel
              client={props.client}
              agent={coordinatorId()!}
              store={previewStore()}
              active
              {...props.preview}
            />
          </View>
        </If>
        <FeedProjectTokens agents={props.agents} />
      </View>
      <If when={ownDialog != null}>
        <QuestionDialog
          dialog={ownDialog!}
          client={props.client}
          questions={questions()}
          agents={props.agents}
          tasks={props.tasks}
        />
      </If>
    </View>
  );
}
