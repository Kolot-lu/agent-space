import { signal } from "nsh";
import type { ChangesetId } from "../../generated";

const openId = signal<ChangesetId | null>(null);

/** Changeset currently shown as the project review overlay. */
export function reviewChangesetId(): ChangesetId | null {
  return openId();
}

/** Opens the review screen for one changeset. */
export function openChangesetReview(id: ChangesetId): void {
  openId.set(id);
}

/** Closes the review overlay and returns to the workspace. */
export function closeChangesetReview(): void {
  openId.set(null);
}
