import type { DaemonClient, ProjectIconCache } from "../../../api";
import type { IconColor, Project } from "../../../generated";
import type { IdentityFieldMarks } from "./identity-diff";
import type { IconEditorMode } from "./identity-icon-editor";
import type { PickProjectIconFn } from "./pick-project-icon";

/** Minimal writable signal shape used by the identity editor modules. */
export type EditorSignal<T> = {
  (): T;
  readonly set: (value: T) => void;
};

/** Shared writable signals for the identity editor. */
export type IdentityEditorSignals = {
  readonly project: EditorSignal<Project>;
  readonly nameDraft: EditorSignal<string>;
  readonly descDraft: EditorSignal<string>;
  readonly emojiDraft: EditorSignal<string>;
  readonly colorDraft: EditorSignal<IconColor>;
  readonly mode: EditorSignal<IconEditorMode>;
  readonly imageData: EditorSignal<string | null>;
  readonly nameError: EditorSignal<string | null>;
  readonly descError: EditorSignal<string | null>;
  readonly iconError: EditorSignal<string | null>;
  readonly switchError: EditorSignal<string | null>;
  readonly marks: EditorSignal<IdentityFieldMarks | null>;
  readonly restored: EditorSignal<boolean>;
  readonly baseline: EditorSignal<Project>;
};

/** Ports shared by icon and text action modules. */
export type IdentityEditorPorts = {
  readonly client: DaemonClient;
  readonly pickImage: PickProjectIconFn;
  readonly getIconCache: () => ProjectIconCache | undefined;
  readonly initialImageData?: string | null;
  readonly applyProject: (next: Project, fromCoordinator: boolean) => void;
  readonly clearMark: (field: "icon" | "name" | "description") => void;
};
