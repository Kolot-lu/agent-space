import { updateProject } from "../../../api";
import type {
  IdentityEditorPorts,
  IdentityEditorSignals,
} from "./identity-editor-signals";
import {
  runIdentitySave,
  type IdentitySaveStatus,
} from "./identity-save-status";

const DESC_MAX = 140;

type TextCtx = Pick<
  IdentityEditorSignals,
  "project" | "nameDraft" | "descDraft" | "nameError" | "descError"
> &
  Pick<IdentityEditorPorts, "client" | "applyProject" | "clearMark"> & {
    readonly saveStatus: IdentitySaveStatus;
  };

/**
 * Name and description save helpers for the identity form.
 */
export function createTextActions(ctx: TextCtx) {
  async function saveName(): Promise<void> {
    const next = ctx.nameDraft().trim();
    if (next === "") {
      ctx.nameDraft.set(ctx.project().name);
      return;
    }
    if (next.length > DESC_MAX || next === ctx.project().name) {
      return;
    }
    await runIdentitySave(ctx.saveStatus, ctx.nameError, async () => {
      ctx.applyProject(
        await updateProject(ctx.client, { id: ctx.project().id, name: next }),
        false,
      );
      ctx.clearMark("name");
    });
  }

  async function saveDescription(): Promise<void> {
    const trimmed = ctx.descDraft().trim();
    if (trimmed.length > DESC_MAX) {
      return;
    }
    const current = ctx.project().description ?? "";
    if (trimmed === current) {
      ctx.descDraft.set(current);
      return;
    }
    await runIdentitySave(ctx.saveStatus, ctx.descError, async () => {
      ctx.applyProject(
        await updateProject(ctx.client, {
          id: ctx.project().id,
          description: trimmed === "" ? null : trimmed,
        }),
        false,
      );
      ctx.clearMark("description");
    });
  }

  return { saveName, saveDescription };
}
