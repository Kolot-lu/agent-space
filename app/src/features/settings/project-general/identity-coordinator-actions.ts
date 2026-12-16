import { cleanup } from "nsh";
import {
  errorMessage,
  setProjectCoordinatorEdits,
  undoProjectIdentity,
  type DaemonClient,
  type ProjectIconCache,
} from "../../../api";
import type { Event, Project } from "../../../generated";
import { identityFieldMarks, type IdentityFieldMarks } from "./identity-diff";
import type {
  EditorSignal,
  IdentityEditorSignals,
} from "./identity-editor-signals";
import type { IdentitySaveStatus } from "./identity-save-status";

const RESTORED_MS = 2500;

/** Clears one session mark; drops the whole marker when none remain. */
export function createClearMark(
  marks: EditorSignal<IdentityFieldMarks | null>,
): (field: "icon" | "name" | "description") => void {
  return (field) => {
    const current = marks();
    if (current == null) {
      return;
    }
    const next = { ...current, [field]: false };
    if (!next.icon && !next.name && !next.description) {
      marks.set(null);
      return;
    }
    marks.set(next);
  };
}

type CoordinatorCtx = {
  readonly project: IdentityEditorSignals["project"];
  readonly nameError: IdentityEditorSignals["nameError"];
  readonly descError: IdentityEditorSignals["descError"];
  readonly iconError: IdentityEditorSignals["iconError"];
  readonly switchError: IdentityEditorSignals["switchError"];
  readonly marks: IdentityEditorSignals["marks"];
  readonly restored: IdentityEditorSignals["restored"];
  readonly baseline: IdentityEditorSignals["baseline"];
  readonly client: DaemonClient;
  readonly getIconCache: () => ProjectIconCache | undefined;
  readonly applyProject: (next: Project, fromCoordinator: boolean) => void;
  readonly loadImage: (
    current: Project,
    cache: ProjectIconCache | undefined,
  ) => Promise<void>;
  readonly saveStatus: IdentitySaveStatus;
};

/**
 * Coordinator-edit switch, undo, and identity event binding.
 */
export function createCoordinatorActions(ctx: CoordinatorCtx) {
  async function onCoordinatorSwitch(enabled: boolean): Promise<void> {
    ctx.switchError.set(null);
    ctx.saveStatus.clearError();
    try {
      await ctx.saveStatus.runSave(async () => {
        ctx.applyProject(
          await setProjectCoordinatorEdits(
            ctx.client,
            ctx.project().id,
            enabled,
          ),
          false,
        );
      });
    } catch (caught) {
      ctx.switchError.set(errorMessage(caught));
    }
  }

  async function undoCoordinator(): Promise<void> {
    ctx.iconError.set(null);
    ctx.nameError.set(null);
    ctx.descError.set(null);
    ctx.saveStatus.clearError();
    try {
      await ctx.saveStatus.runSave(async () => {
        const saved = await undoProjectIdentity(ctx.client, ctx.project().id);
        ctx.applyProject(saved, false);
        ctx.marks.set(null);
        ctx.getIconCache()?.invalidate(ctx.project().id);
        await ctx.loadImage(saved, ctx.getIconCache());
        ctx.restored.set(true);
        setTimeout(() => ctx.restored.set(false), RESTORED_MS);
      });
    } catch (caught) {
      ctx.nameError.set(errorMessage(caught));
    }
  }

  function bindIdentityEvents(): void {
    const unsub = ctx.client.subscribe((event: Event) => {
      // Data sync for `project_saved` is session → props → bindPropSync.
      // Handling it here would reset the undo baseline before the coordinator
      // identity event arrives (both are published for one MCP update).
      if (
        event.type === "project_identity_changed_by_coordinator" &&
        event.project.id === ctx.project().id
      ) {
        applyCoordinatorEvent(ctx, event.project);
      }
    });
    cleanup(unsub);
  }

  return { onCoordinatorSwitch, undoCoordinator, bindIdentityEvents };
}

function applyCoordinatorEvent(
  ctx: Pick<CoordinatorCtx, "baseline" | "marks" | "applyProject">,
  next: Project,
): void {
  const nextMarks = identityFieldMarks(ctx.baseline(), next, Date.now());
  if (nextMarks.icon || nextMarks.name || nextMarks.description) {
    ctx.marks.set(nextMarks);
  }
  ctx.applyProject(next, true);
}
