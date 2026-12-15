import { errorMessage, updateProject } from "../../../api";
import type {
  IdentityEditorPorts,
  IdentityEditorSignals,
} from "./identity-editor-signals";

type TextCtx = Pick<
  IdentityEditorSignals,
  "project" | "nameDraft" | "descDraft" | "nameError" | "descError"
> &
  Pick<IdentityEditorPorts, "client" | "applyProject" | "clearMark">;

/**
 * Name and description save helpers for the identity form.
 */
export function createTextActions(ctx: TextCtx) {
  async function saveName(): Promise<void> {
    const next = ctx.nameDraft().trim();
    if (next === "" || next === ctx.project().name) {
      ctx.nameDraft.set(ctx.project().name);
      return;
    }
    ctx.nameError.set(null);
    try {
      ctx.applyProject(
        await updateProject(ctx.client, {
          id: ctx.project().id,
          name: next,
        }),
        false,
      );
      ctx.clearMark("name");
    } catch (caught) {
      ctx.nameError.set(errorMessage(caught));
    }
  }

  async function saveDescription(): Promise<void> {
    const trimmed = ctx.descDraft().trim();
    const current = ctx.project().description ?? "";
    if (trimmed === current) {
      ctx.descDraft.set(current);
      return;
    }
    ctx.descError.set(null);
    try {
      ctx.applyProject(
        await updateProject(ctx.client, {
          id: ctx.project().id,
          description: trimmed === "" ? null : trimmed,
        }),
        false,
      );
      ctx.clearMark("description");
    } catch (caught) {
      ctx.descError.set(errorMessage(caught));
    }
  }

  return { saveName, saveDescription };
}
