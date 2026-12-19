import { Store } from "./store";
import type { ItemId } from "./types";

/** Looks up an item through the store. */
export function findItem(id: ItemId) {
  return Store.open().get(id);
}

/** Formats a missing-item message. */
export const missingLabel = (id: ItemId) => `missing:${id}`;
