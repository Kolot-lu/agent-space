import { View } from "nsh";
import type { StorageItem, StorageItemKind } from "../../generated";
import { Chip } from "../../ui";
import type { StorageController, StorageFilter } from "./controller";
import { formatStorageSize, kindIcon } from "./format";
import { kindBytes } from "./rows";

const FILTERS: readonly {
  readonly id: StorageFilter;
  readonly label: string;
  readonly kind?: StorageItemKind;
}[] = [
  { id: "all", label: "All" },
  { id: "worktree", label: "Worktrees", kind: "worktree" },
  { id: "cache", label: "Caches", kind: "cache" },
  { id: "temp", label: "Temp", kind: "temp" },
  { id: "artifact", label: "Artifacts", kind: "artifact" },
];

export type KindChipsProps = {
  readonly items: readonly StorageItem[];
  readonly controller: StorageController;
};

/**
 * Kind chips that filter the items list.
 */
export function KindChips(props: KindChipsProps) {
  return (
    <View
      testID="storage-kind-chips"
      accessibilityLabel="Filter by kind"
      class="flex-row flex-wrap gap-1.5"
    >
      <Each of={FILTERS} key={(filter) => filter.id}>
        {(filter) => (
          <Chip
            testID={`storage-chip-${filter().id}`}
            label={filter().label}
            value={formatStorageSize(
              kindBytes(props.items, filter().kind ?? "all"),
            )}
            icon={filter().kind != null ? kindIcon(filter().kind!) : "list"}
            selected={props.controller.filter() === filter().id}
            onPress={() => props.controller.setFilter(filter().id)}
          />
        )}
      </Each>
    </View>
  );
}
