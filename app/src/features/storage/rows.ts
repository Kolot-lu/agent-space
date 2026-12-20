import type { StorageItem, StorageItemKind } from "../../generated";
import type { StorageFilter } from "./controller";

export type StorageRow = {
  readonly item: StorageItem;
  readonly nested: boolean;
  readonly parentPath?: string;
};

/**
 * Top-level items largest first, with expanded worktree caches.
 */
export function visibleStorageRows(
  items: readonly StorageItem[],
  filter: StorageFilter,
  expanded: ReadonlySet<string>,
): StorageRow[] {
  const top = [...items].sort((a, b) => b.bytes - a.bytes);
  const rows: StorageRow[] = [];
  for (const item of top) {
    const kids = item.children;
    const showParent =
      filter === "all" ||
      item.kind === filter ||
      (filter === "cache" && kids.length > 0);
    if (!showParent) {
      continue;
    }
    rows.push({ item, nested: false });
    const open = expanded.has(item.id) || filter === "cache";
    if (kids.length > 0 && open) {
      for (const child of [...kids].sort((a, b) => b.bytes - a.bytes)) {
        if (filter === "all" || filter === "cache" || child.kind === filter) {
          rows.push({ item: child, nested: true, parentPath: item.rel_path });
        }
      }
    }
  }
  return rows;
}

export function kindBytes(
  items: readonly StorageItem[],
  kind: StorageItemKind | "all",
): number {
  const flat = flatten(items);
  if (kind === "all") {
    return flat
      .filter((item) => !isNested(items, item.id))
      .reduce((sum, item) => sum + item.bytes, 0);
  }
  return flat
    .filter((item) => item.kind === kind)
    .reduce((sum, item) => sum + item.bytes, 0);
}

function flatten(items: readonly StorageItem[]): StorageItem[] {
  const out: StorageItem[] = [];
  for (const item of items) {
    out.push(item, ...item.children);
  }
  return out;
}

function isNested(items: readonly StorageItem[], id: string): boolean {
  return items.some((item) => item.children.some((child) => child.id === id));
}
