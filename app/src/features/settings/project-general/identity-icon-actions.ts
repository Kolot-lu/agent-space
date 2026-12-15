import {
  errorMessage,
  getProjectIcon,
  setProjectIconImage,
  updateProject,
  type ProjectIconCache,
} from "../../../api";
import type { Project } from "../../../generated";
import { firstGrapheme, modeFromIcon } from "./identity-diff";
import type { IconEditorMode } from "./identity-icon-editor";
import type {
  IdentityEditorPorts,
  IdentityEditorSignals,
} from "./identity-editor-signals";

type IconCtx = IdentityEditorSignals & IdentityEditorPorts;

/**
 * Upload / emoji / monogram saves and image byte loading for the identity form.
 */
export function createIconActions(ctx: IconCtx) {
  let loadedImageKey: string | null = null;
  let inflightImageKey: string | null = null;

  async function loadImage(
    current: Project,
    cache: ProjectIconCache | undefined,
  ): Promise<void> {
    if (current.icon.kind !== "image") {
      loadedImageKey = null;
      inflightImageKey = null;
      if (ctx.initialImageData == null) {
        ctx.imageData.set(null);
      }
      return;
    }
    const key = `${current.id}:${current.icon.url}`;
    if (loadedImageKey === key || inflightImageKey === key) {
      return;
    }
    if (trySeedInitialImage(key)) {
      return;
    }
    inflightImageKey = key;
    try {
      await fetchImageBytes(current, cache, key);
    } finally {
      if (inflightImageKey === key) {
        inflightImageKey = null;
      }
    }
  }

  function trySeedInitialImage(key: string): boolean {
    if (
      ctx.initialImageData == null ||
      ctx.initialImageData === "" ||
      loadedImageKey != null
    ) {
      return false;
    }
    loadedImageKey = key;
    ctx.imageData.set(ctx.initialImageData);
    return true;
  }

  async function fetchImageBytes(
    current: Project,
    cache: ProjectIconCache | undefined,
    key: string,
  ): Promise<void> {
    if (cache != null) {
      const url = await cache.getDataUrl(current.id);
      if (ctx.project().id === current.id) {
        loadedImageKey = key;
        ctx.imageData.set(url);
      }
      return;
    }
    try {
      const icon = await getProjectIcon(ctx.client, current.id);
      if (ctx.project().id === current.id) {
        loadedImageKey = key;
        ctx.imageData.set(`data:${icon.mime};base64,${icon.data_base64}`);
      }
    } catch {
      if (ctx.project().id === current.id) {
        loadedImageKey = null;
        ctx.imageData.set(null);
      }
    }
  }

  async function saveEmojiIcon(): Promise<void> {
    const emoji = firstGrapheme(ctx.emojiDraft());
    if (emoji === "") {
      return;
    }
    const color = ctx.colorDraft();
    const current = ctx.project().icon;
    if (
      current.kind === "emoji" &&
      current.emoji === emoji &&
      current.color === color
    ) {
      return;
    }
    ctx.iconError.set(null);
    try {
      ctx.applyProject(
        await updateProject(ctx.client, {
          id: ctx.project().id,
          icon: { kind: "emoji", emoji, color },
        }),
        false,
      );
      ctx.clearMark("icon");
    } catch (caught) {
      ctx.iconError.set(errorMessage(caught));
    }
  }

  async function saveMonogram(): Promise<void> {
    if (ctx.project().icon.kind === "monogram") {
      ctx.mode.set("monogram");
      return;
    }
    ctx.iconError.set(null);
    try {
      ctx.applyProject(
        await updateProject(ctx.client, {
          id: ctx.project().id,
          icon: { kind: "monogram" },
        }),
        false,
      );
      ctx.clearMark("icon");
    } catch (caught) {
      ctx.iconError.set(errorMessage(caught));
    }
  }

  async function uploadImage(): Promise<void> {
    ctx.iconError.set(null);
    try {
      const path = await ctx.pickImage("Choose a project icon");
      if (path == null || path === "") {
        ctx.mode.set(modeFromIcon(ctx.project()));
        return;
      }
      const saved = await setProjectIconImage(
        ctx.client,
        ctx.project().id,
        path,
      );
      ctx.applyProject(saved, false);
      ctx.clearMark("icon");
      ctx.getIconCache()?.invalidate(ctx.project().id);
      await loadImage(saved, ctx.getIconCache());
    } catch (caught) {
      ctx.iconError.set(errorMessage(caught));
      ctx.mode.set(modeFromIcon(ctx.project()));
    }
  }

  function onModeChange(next: IconEditorMode): void {
    ctx.mode.set(next);
    if (next === "upload") {
      void uploadImage();
      return;
    }
    if (next === "monogram") {
      void saveMonogram();
      return;
    }
    if (ctx.emojiDraft() === "") {
      ctx.emojiDraft.set("📁");
    }
    void saveEmojiIcon();
  }

  return {
    loadImage,
    saveEmojiIcon,
    saveMonogram,
    uploadImage,
    onModeChange,
  };
}
