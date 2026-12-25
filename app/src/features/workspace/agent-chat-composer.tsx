import {
  createAttachmentCache,
  type DaemonClient,
} from "../../api";
import { View, type JSX } from "nsh";
import type { Agent, AttachmentId, ProjectId } from "../../generated";
import { Composer, type ComposerHandle } from "../../ui";
import { WorkingIndicator } from "./working-indicator";
import { createComposerSources } from "./composer-suggestions";
import { createComposerAttachments } from "./composer-attachments";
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
  readonly onSend: (
    text: string,
    attachments: readonly AttachmentId[],
  ) => void | Promise<void>;
  readonly disabled?: boolean;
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
    await props.onSend(props.draft, ids);
    attachments.clear();
  }

  return (
    <View class="flex-none">
      <If when={props.working === true}>
        <WorkingIndicator />
      </If>
    <Composer
      testID={props.testID ?? "workspace-send-input"}
      sendTestID={props.sendTestID ?? "workspace-send"}
      stopTestID={props.stopTestID ?? "workspace-composer-stop"}
      value={props.draft}
      onChange={props.onDraft}
      onSend={() => void send()}
      placeholder={props.placeholder ?? "Message the agent"}
      accessibilityLabel={props.accessibilityLabel ?? "Message the agent"}
      targetName={targetName()}
      disabled={props.disabled}
      sending={props.sending}
      working={props.working}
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
