import type {
  AttachmentId,
  PlanEntry,
  ToolCallStatus,
  ToolKind,
} from "../../../generated";

/**
 * One feed / activity row after grouping raw {@link AgentEvent}s.
 * Ids stay stable across re-grouping (first event `seq`) so a streaming
 * message keeps its list key while chunks append.
 */
export type TranscriptItem =
  | {
      readonly type: "user";
      readonly id: string;
      readonly text: string;
      readonly attachments: readonly AttachmentId[];
      readonly at: number;
    }
  | {
      readonly type: "message";
      readonly id: string;
      readonly text: string;
      /** True while no turn-ending event has followed this reply's chunks. */
      readonly streaming: boolean;
    }
  | { readonly type: "thought"; readonly id: string; readonly text: string }
  | {
      readonly type: "tool";
      readonly id: string;
      readonly callId: string;
      readonly title: string;
      readonly toolKind: ToolKind;
      /** What a command is for, when the provider sent it. */
      readonly description?: string;
      /** Edit line counts, when known. */
      readonly added?: number;
      readonly removed?: number;
      /** Absent when the turn ended with no result (no badge). */
      readonly status?: ToolCallStatus;
      readonly output?: string;
    }
  | { readonly type: "started"; readonly id: string }
  | {
      /** Session closed to free memory, or reopened. */
      readonly type: "session";
      readonly id: string;
      readonly closed: boolean;
      readonly text: string;
    }
  | { readonly type: "error"; readonly id: string; readonly message: string }
  | {
      readonly type: "limit";
      readonly id: string;
      readonly kind: string;
      readonly resetsAt?: number;
      readonly message: string;
    }
  | {
      readonly type: "exited";
      readonly id: string;
      readonly exitCode?: number;
    }
  | {
      readonly type: "plan";
      readonly id: string;
      readonly entries: readonly PlanEntry[];
    }
  | {
      readonly type: "permission";
      readonly id: string;
      readonly requestId: string;
      /** Tool title when known from the pending store or a paired tool row. */
      readonly toolTitle?: string;
    };

/** Max lines shown for tool output before the "Show all" toggle. */
export const TOOL_OUTPUT_COLLAPSE_LINES = 6;

/** Max characters in the collapsed tool-output preview before "Show all". */
export const TOOL_OUTPUT_COLLAPSE_CHARS = 600;
