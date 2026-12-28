import type { DaemonClient } from "../../api";
import type {
  Agent,
  AgentId,
  AttachmentId,
  LimitState,
  PermissionRequest,
  PromptDelivery,
  ProviderInfo,
} from "../../generated";
import type { CommandsStore } from "../commands";
import type { AnswerPermissionFn } from "../permissions";
import type { SessionsStore } from "../sessions";
import type { ComposerHandle } from "../../ui";
import type { PickChatFilesFn } from "./pick-chat-files";
import type { AgentFacts } from "./agent-status";
import type { AgentSideOptions } from "./agent-side-panel";
import type { AgentActionHandlers } from "./agent-actions-props";

export type AgentDetailProps = {
  readonly agent: Agent | null;
  readonly client?: DaemonClient;
  readonly busy?: boolean;
  readonly error?: string | null;
  /** Why nothing can be sent right now: the device is not connected. */
  readonly offline?: string | null;
  readonly pending?: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly commandsStore?: CommandsStore;
  readonly factsFor?: (agent: AgentId) => AgentFacts;
  readonly onSelectCommands?: () => void;
  readonly onSend?: (
    agent: Agent,
    text: string,
    attachments?: readonly AttachmentId[],
  ) => void | Promise<PromptDelivery | void>;
  readonly pickFiles?: PickChatFilesFn;
  /** Screenshot harness: show the drop overlay without a real drag. */
  readonly previewDrop?: {
    readonly fileCount: number;
    readonly names: readonly string[];
  };
  readonly onComposerReady?: (handle: ComposerHandle) => void;
  readonly onBindPasteImage?: (
    paste: (bytes: Uint8Array, mime: string) => Promise<void>,
  ) => void;
  readonly onAnswerPermission?: AnswerPermissionFn;
  readonly onTurnFinished?: () => void;
  readonly providers?: readonly ProviderInfo[];
  /** Active provider limits from `list_limits`. */
  readonly limits?: readonly LimitState[];
  /** Clock for relative "in N min" text (minute tick). */
  readonly nowMs?: number;
  /** Project agents, used to name an answering agent on a question. */
  readonly agents?: readonly Agent[];
  /** Device name, view-only flag and test hooks of the Details / Preview column. */
  readonly side?: AgentSideOptions;
  /** Device-wide session slots (queue position, kept awake, closed limit wait). */
  readonly sessions?: SessionsStore;
} & AgentActionHandlers;
