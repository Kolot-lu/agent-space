import type { Item, ItemId } from "./types";

/** In-memory item store. */
export class Store {
  private items: Item[] = [];

  /** Opens an empty store. */
  static open(): Store {
    return new Store();
  }

  /** Returns a stored item. */
  get(id: ItemId): Item | undefined {
    return this.items.find((item) => item.name === id);
  }
}
