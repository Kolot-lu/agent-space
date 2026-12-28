import {
  createAttachmentCache,
  type DaemonClient,
} from "../../api";
import { View, cleanup, signal, type JSX } from "nsh";
import type {
  Agent,
  AgentId,
  AttachmentId,
  ProjectId,
  PromptDelivery,
} from "../../generated";
import { Composer, type ComposerHandle } from "../../ui";
import { WorkingIndicator } from "./working-indicator";
import { createComposerSources } from "./composer-suggestions";
import { createComposerAttachments } from "./composer-attachments";
import { DELIVERY_NOTE_MS, deliveryNote } from "./delivery-note";
import { QueuedPrompts } from "./queued-prompts";
import { createQueuedPrompts } from "./queued-prompts-state";
import {
  defaultPickChatFiles,
  type PickChatFilesFn,
} from "./pick-chat-files";

export type AgentChatComposerProps = {
  readonly agent?: Agent;
  readonly projectId?: ProjectId;
  readonly client?: DaemonClient;
  readonly draft: string;
  readonly onDraft: (value: string) => void;
  /** Resolves with what happened to the message (sent, steered or queued) when known. */
  readonly onSend: (
    text: string,
    attachments: readonly AttachmentId[],
  ) => void | Promise<PromptDelivery | void>;
  /** Agent whose queued messages are shown when `agent` is not set (the coordinator Feed). */
  readonly queueAgentId?: AgentId | null;
  readonly disabled?: boolean;
  /** Why nothing can be sent right now; typing still works and the draft stays. */
  readonly sendBlocked?: string | null;
  readonly sending?: boolean;
  readonly working?: boolean;
  readonly onStop?: () => void;
  readonly pickFiles?: PickChatFilesFn;
  readonly onBindDrop?: (
    addPaths: (paths: readonly string[]) => Promise<void>,
  ) => void;
  readonly onReady?: (handle: ComposerHandle) => void;
  readonly onBindPasteImage?: (
    paste: (bytes: Uint8Array, mime: string) => Promise<void>,
  ) => void;
  readonly testID?: string;
  readonly sendTestID?: string;
  readonly stopTestID?: string;
  readonly placeholder?: string;
  readonly accessibilityLabel?: string;
  readonly targetName?: string;
  /** Toolbar chips (model, effort, permission mode). */
  readonly toolbar?: JSX.Element;
  /** Project agents offered by `@`. */
  readonly agents?: readonly Agent[];
};

/**
 * Chat composer with paste, pick, chips, and drop binding.
 * Used by agent detail and the coordinator Feed.
 */
export function AgentChatComposer(props: AgentChatComposerProps) {
  const cache =
    props.client != null ? createAttachmentCache(props.client) : null;
  const attachments = createComposerAttachments({
    client: () => props.client,
    project: () => props.agent?.project_id ?? props.projectId,
    cache: () => cache,
  });
  const sources = createComposerSources({
    client: () => props.client,
    project: () => props.agent?.project_id ?? props.projectId,
    agents: () => props.agents ?? [],
  });
  const pickFiles = props.pickFiles ?? defaultPickChatFiles;
  const canAttach = () => props.client != null && props.disabled !== true;
  const targetName = () => props.targetName ?? props.agent?.name ?? "agent";
  const queue = createQueuedPrompts({
    client: () => props.client,
    agent: () => props.agent?.id ?? props.queueAgentId ?? null,
  });
  const notice = signal<string | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(noticeTimer));

  function showDelivery(delivery: PromptDelivery | void | null): void {
    clearTimeout(noticeTimer);
    notice.set(deliveryNote(delivery ?? null, targetName()));
    noticeTimer = setTimeout(() => notice.set(null), DELIVERY_NOTE_MS);
  }
  props.onBindDrop?.((paths) => attachments.addPaths(paths));
  props.onBindPasteImage?.((bytes, mime) =>
    attachments.addScreenshot(bytes, mime),
  );

  async function pick(): Promise<void> {
    if (!canAttach()) {
      return;
    }
    const paths = await pickFiles("Attach files");
    await attachments.addPaths(paths);
  }

  async function send(): Promise<void> {
    const ids = attachments.readyIds();
    const delivery = await props.onSend(props.draft, ids);
    attachments.clear();
    showDelivery(delivery);
  }

  async function sendQueuedNow(): Promise<void> {
    showDelivery(await queue.sendNow());
  }

  return (
    <View class="flex-none">
      <If when={props.working === true}>
        <WorkingIndicator />
      </If>
      <QueuedPrompts
        state={queue}
        working={props.working === true}
        onSendNow={() => void sendQueuedNow()}
        testID={`${props.testID ?? "workspace-send-input"}-queue`}
      />
    <Composer
      testID={props.testID ?? "workspace-send-input"}
      sendTestID={props.sendTestID ?? "workspace-send"}
      stopTestID={props.stopTestID ?? "workspace-composer-stop"}
      value={props.draft}
      onChange={props.onDraft}
      // The caller shows why a send failed; the text and the attachments stay.
      onSend={() => void send().catch(() => undefined)}
      placeholder={props.placeholder ?? "Message the agent"}
      accessibilityLabel={props.accessibilityLabel ?? "Message the agent"}
      targetName={targetName()}
      disabled={props.disabled}
      sendBlocked={props.sendBlocked}
      sending={props.sending}
      working={props.working}
      notice={props.sendBlocked ?? notice()}
      onStop={props.onStop}
      toolbar={props.toolbar}
      suggestions={sources}
      attachments={attachments.chips()}
      canSendAttachments={attachments.canSend()}
      onRemoveAttachment={(id) => attachments.remove(id)}
      onAttach={canAttach() ? () => void pick() : undefined}
      onReady={props.onReady}
      onPasteImage={
        canAttach()
          ? (bytes, mime) => attachments.addScreenshot(bytes, mime)
          : undefined
      }
      onPasteFiles={
        canAttach() ? (paths) => attachments.addPaths(paths) : undefined
      }
    />
    </View>
  );
}
