import { computed, effect, linkedSignal, signal, untracked } from "nsh";
import type { DaemonClient, ProjectIconCache } from "../../../api";
import type { IconColor, Project, ProjectIcon } from "../../../generated";
import {
  createClearMark,
  createCoordinatorActions,
} from "./identity-coordinator-actions";
import {
  colorFromProject,
  emojiFromProject,
  firstGrapheme,
  iconEqual,
  modeFromIcon,
  type IdentityFieldMarks,
} from "./identity-diff";
import { createIconActions, DEFAULT_EMOJI } from "./identity-icon-actions";
import type { IdentityEditorSignals } from "./identity-editor-signals";
import {
  createDebouncedSave,
  createIdentitySaveStatus,
} from "./identity-save-status";
import { createTextActions } from "./identity-text-actions";
import type { PickProjectIconFn } from "./pick-project-icon";

const DESC_MAX = 140;

export type IdentityEditorController = ReturnType<typeof createIdentityEditor>;

export type CreateIdentityEditorOptions = {
  readonly client: DaemonClient;
  readonly initial: Project;
  readonly getIconCache: () => ProjectIconCache | undefined;
  readonly initialImageData?: string | null;
  readonly pickImage: PickProjectIconFn;
  readonly getPropsProject: () => Project;
};

/**
 * Composes identity editor signals with icon, text and coordinator actions.
 */
export function createIdentityEditor(options: CreateIdentityEditorOptions) {
  const signals = createSignals(
    options.initial,
    options.initialImageData,
    options.getPropsProject,
  );
  const saveStatus = createIdentitySaveStatus();
  const applyProject = makeApplyProject(signals);
  const clearMark = createClearMark(signals.marks);
  const actions = wireActions(options, signals, applyProject, clearMark, saveStatus);
  const nameDebounce = createDebouncedSave(actions.saveName);
  const descDebounce = createDebouncedSave(actions.saveDescription);
  const emojiDebounce = createDebouncedSave(actions.saveEmojiIcon);
  bindEffects(options, signals, actions.loadImage, actions.bindIdentityEvents);
  return {
    DESC_MAX,
    ...pickSignals(signals),
    saveStatus: saveStatus.status,
    previewIcon: () => previewIcon(signals),
    saveName: actions.saveName,
    saveDescription: actions.saveDescription,
    saveEmojiIcon: actions.saveEmojiIcon,
    onModeChange: actions.onModeChange,
    onCoordinatorSwitch: actions.onCoordinatorSwitch,
    undoCoordinator: actions.undoCoordinator,
    onNameChange: (value: string) => {
      signals.nameDraft.set(value);
      signals.nameError.set(null);
      saveStatus.clearError();
      nameDebounce.schedule();
    },
    onNameCommit: () => {
      nameDebounce.flush();
    },
    onDescChange: (value: string) => {
      signals.descDraft.set(value.slice(0, DESC_MAX));
      signals.descError.set(null);
      saveStatus.clearError();
      descDebounce.schedule();
    },
    onDescCommit: () => {
      descDebounce.flush();
    },
    onEmojiChange: (value: string) => {
      signals.emojiDraft.set(value);
      signals.iconError.set(null);
      saveStatus.clearError();
      emojiDebounce.schedule();
    },
    onEmojiCommit: () => {
      emojiDebounce.flush();
    },
    onColorChange: (color: IconColor) => {
      signals.colorDraft.set(color);
      saveStatus.clearError();
      emojiDebounce.cancel();
      void actions.saveEmojiIcon();
    },
  };
}

function previewIcon(signals: IdentityEditorSignals): ProjectIcon {
  if (signals.mode() !== "emoji") {
    return signals.project().icon;
  }
  const emoji = firstGrapheme(signals.emojiDraft()) || DEFAULT_EMOJI;
  return { kind: "emoji", emoji, color: signals.colorDraft() };
}

function wireActions(
  options: CreateIdentityEditorOptions,
  signals: IdentityEditorSignals,
  applyProject: (next: Project, fromCoordinator: boolean) => void,
  clearMark: (field: "icon" | "name" | "description") => void,
  saveStatus: ReturnType<typeof createIdentitySaveStatus>,
) {
  const icons = createIconActions({
    ...signals,
    client: options.client,
    pickImage: options.pickImage,
    getIconCache: options.getIconCache,
    initialImageData: options.initialImageData,
    applyProject,
    clearMark,
    saveStatus,
  });
  const text = createTextActions({
    project: signals.project,
    nameDraft: signals.nameDraft,
    descDraft: signals.descDraft,
    nameError: signals.nameError,
    descError: signals.descError,
    client: options.client,
    applyProject,
    clearMark,
    saveStatus,
  });
  const coordinator = createCoordinatorActions({
    project: signals.project,
    nameError: signals.nameError,
    descError: signals.descError,
    iconError: signals.iconError,
    switchError: signals.switchError,
    marks: signals.marks,
    restored: signals.restored,
    baseline: signals.baseline,
    client: options.client,
    getIconCache: options.getIconCache,
    applyProject,
    loadImage: icons.loadImage,
    saveStatus,
  });
  return {
    loadImage: icons.loadImage,
    saveEmojiIcon: icons.saveEmojiIcon,
    onModeChange: icons.onModeChange,
    saveName: text.saveName,
    saveDescription: text.saveDescription,
    onCoordinatorSwitch: coordinator.onCoordinatorSwitch,
    undoCoordinator: coordinator.undoCoordinator,
    bindIdentityEvents: coordinator.bindIdentityEvents,
  };
}

function bindEffects(
  options: CreateIdentityEditorOptions,
  signals: IdentityEditorSignals,
  loadImage: ReturnType<typeof createIconActions>["loadImage"],
  bindIdentityEvents: () => void,
): void {
  effect(() => {
    void loadImage(signals.project(), options.getIconCache());
  });
  effect(() => {
    bindIdentityEvents();
  });
}

function pickSignals(signals: IdentityEditorSignals) {
  return {
    project: signals.project,
    nameDraft: signals.nameDraft,
    descDraft: signals.descDraft,
    emojiDraft: signals.emojiDraft,
    colorDraft: signals.colorDraft,
    mode: signals.mode,
    imageData: signals.imageData,
    nameError: signals.nameError,
    descError: signals.descError,
    iconError: signals.iconError,
    switchError: signals.switchError,
    marks: signals.marks,
    restored: signals.restored,
  };
}

function createSignals(
  initial: Project,
  initialImageData: string | null | undefined,
  getPropsProject: () => Project,
): IdentityEditorSignals {
  // Drafts follow the project from props (only when its identity changed) and
  // keep local edits until then.
  const incoming = computed(() => getPropsProject(), { equals: sameIdentity });
  const project = linkedSignal(() => incoming(), { equals: sameIdentity });
  const incomingId = computed(() => incoming().id);
  return {
    project,
    nameDraft: linkedSignal(() => incoming().name),
    descDraft: linkedSignal(() => incoming().description ?? ""),
    emojiDraft: linkedSignal(() => emojiFromProject(incoming())),
    colorDraft: linkedSignal<IconColor>(() => colorFromProject(incoming())),
    mode: linkedSignal(() => modeFromIcon(incoming())),
    imageData: signal<string | null>(initialImageData ?? null),
    nameError: signal<string | null>(null),
    descError: signal<string | null>(null),
    iconError: signal<string | null>(null),
    switchError: signal<string | null>(null),
    marks: linkedSignal<IdentityFieldMarks | null>(() => {
      incomingId();
      return null;
    }),
    restored: signal(false),
    baseline: linkedSignal(() => {
      incomingId();
      return untracked(incoming);
    }),
  };
}

function syncDrafts(signals: IdentityEditorSignals, next: Project): void {
  signals.project.set(next);
  signals.nameDraft.set(next.name);
  signals.descDraft.set(next.description ?? "");
  signals.emojiDraft.set(emojiFromProject(next));
  signals.colorDraft.set(colorFromProject(next));
  signals.mode.set(modeFromIcon(next));
}

function makeApplyProject(signals: IdentityEditorSignals) {
  return (next: Project, fromCoordinator: boolean): void => {
    syncDrafts(signals, next);
    if (!fromCoordinator) {
      signals.baseline.set(next);
    }
  };
}

function sameIdentity(next: Project, prev: Project): boolean {
  return (
    next.id === prev.id &&
    next.name === prev.name &&
    (next.description ?? "") === (prev.description ?? "") &&
    next.coordinator_can_edit_identity === prev.coordinator_can_edit_identity &&
    iconEqual(next.icon, prev.icon)
  );
}
