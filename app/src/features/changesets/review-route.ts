import { signal } from "nsh";
import type { ChangesetId, ProjectId } from "../../generated";

type Picked = { readonly id: ChangesetId; readonly project: ProjectId | null };
type Navigator = { readonly project: () => ProjectId; readonly show: () => void };

const picked = signal<Picked | null>(null);
let navigator: Navigator | null = null;

/** Changeset picked for `project`'s Changes page; null shows the first one waiting. */
export function selectedChangesetId(project: ProjectId): ChangesetId | null {
  const last = picked();
  return last != null && (last.project == null || last.project === project) ? last.id : null;
}

/** Picks the changeset the Changes page of `project` shows, without navigating. */
export function selectChangeset(id: ChangesetId, project: ProjectId): void {
  picked.set({ id, project });
}

/** Forgets the picked changeset so the Changes page shows the first one waiting. */
export function clearChangesetPick(): void {
  picked.set(null);
}

/** Opens the open project's Changes page on one changeset (top-bar chip, messages, history). */
export function openChangesetReview(id: ChangesetId): void {
  const target = navigator;
  picked.set({ id, project: target?.project() ?? null });
  target?.show();
}

/**
 * Lets the open workspace switch to its Changes section when a changeset is opened.
 * Returns the unbind function.
 */
export function bindChangesNavigator(next: Navigator): () => void {
  navigator = next;
  return () => {
    if (navigator === next) {
      navigator = null;
    }
  };
}
