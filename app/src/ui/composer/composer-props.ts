import type { JSX } from "nsh";
import type { ComposerAttachmentChip } from "./attachment-chip";
import type { ComposerPasteHandlers } from "./composer-paste";
import type { SuggestionSources } from "./suggestion-items";

/** Imperative helpers for harness tests (same path as clipboard paste). */
export type ComposerHandle = {
  readonly pasteSmart: (text: string) => boolean;
  readonly pasteMedia: () => Promise<boolean>;
};

export type ComposerProps = ComposerPasteHandlers & {
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly onSend: () => void;
  readonly placeholder?: string;
  readonly accessibilityLabel?: string;
  readonly disabled?: boolean;
  /** Why nothing can be sent right now; typing still works and the draft stays. */
  readonly sendBlocked?: string | null;
  readonly sending?: boolean;
  /** Agent / coordinator is working; Stop shows next to Send when `onStop` is set. */
  readonly working?: boolean;
  /** Short note under the field after a send (e.g. "Queued · sends when the turn ends"). */
  readonly notice?: string | null;
  /** Interrupt the in-flight turn (wired to pause/cancel by the screen). */
  readonly onStop?: () => void;
  /** Name used in working copy and Stop’s accessibility label (e.g. agent name). */
  readonly targetName?: string;
  /** Called once with paste helpers (headless paste may skip RichEditor hooks). */
  readonly onReady?: (handle: ComposerHandle) => void;
  readonly testID?: string;
  readonly sendTestID?: string;
  readonly stopTestID?: string;
  /** Cap for the growing field (~40% of a typical pane). */
  readonly maxHeight?: number;
  /** Pending attachment chips shown above the editor. */
  readonly attachments?: readonly ComposerAttachmentChip[];
  readonly onRemoveAttachment?: (id: string) => void;
  /** Paperclip: open the native file picker. Hidden when omitted. */
  readonly onAttach?: () => void;
  /** Ready attachment ids exist, so Send may fire with empty text. */
  readonly canSendAttachments?: boolean;
  /** Chips shown after the paperclip (provider·model, effort, permission mode). */
  readonly toolbar?: JSX.Element;
  /** Agents, files and skills offered by `@` and `/`. */
  readonly suggestions?: SuggestionSources;
};

