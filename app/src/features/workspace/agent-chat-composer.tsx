import {
  createAttachmentCache,
  errorMessage,
  type DaemonClient,
} from "../../api";
import { View, type JSX } from "nsh";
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
import { createConversation, type Conversation } from "./conversation";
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
  /** The field's text, files and sending state; without one the composer keeps its own. */
  readonly conversation?: Conversation;
  /** The user changed the text. */
  readonly onEdit?: () => void;
  /** Awaited before the message leaves the field; it may never settle (the user said no). */
  readonly beforeSend?: () => Promise<void> | void;
  /** The agent sleeps: a send wakes it first and takes a while. */
  readonly asleep?: boolean;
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
  const own = createConversation();
  const conversation = (): Conversation => props.conversation ?? own;
  const cache =
    props.client != null ? createAttachmentCache(props.client) : null;
  const attachments = createComposerAttachments({
    client: () => props.client,
    project: () => props.agent?.project_id ?? props.projectId,
    cache: () => cache,
    draft: () => conversation().attachments,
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
    const target = conversation();
    const ready = props.beforeSend?.();
    if (ready != null) {
      await ready;
    }
    if (target.sending() != null) {
      return;
    }
    const name = targetName();
    const text = target.draft();
    const ids = attachments.readyIds();
    const putBack = attachments.take();
    target.sending.set(props.asleep === true ? `Waking up ${name} to send…` : "Sending…");
    target.draft.set("");
    target.error.set(null);
    target.delivery.set(null);
    try {
      target.showDelivery(await props.onSend(text, ids), name);
    } catch (err) {
      // What was typed meanwhile stays, after the message that did not go.
      const typed = target.draft();
      target.draft.set(typed.trim() === "" ? text : `${text}\n\n${typed}`);
      putBack();
      target.error.set(errorMessage(err));
    } finally {
      target.sending.set(null);
    }
  }

  async function sendQueuedNow(): Promise<void> {
    const target = conversation();
    target.showDelivery(await queue.sendNow(), targetName());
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
      value={conversation().draft()}
      onChange={(value) => {
        conversation().draft.set(value);
        props.onEdit?.();
      }}
      onSend={() => void send()}
      placeholder={props.placeholder ?? "Message the agent"}
      accessibilityLabel={props.accessibilityLabel ?? "Message the agent"}
      targetName={targetName()}
      disabled={props.disabled}
      sendBlocked={props.sendBlocked}
      sending={conversation().sending() != null}
      working={props.working}
      notice={
        props.sendBlocked ?? conversation().sending() ?? conversation().delivery()
      }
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
