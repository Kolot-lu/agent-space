import { View } from "nsh";
import { Chip, Icon, TextInput } from "../../ui";
import type { KindCount } from "../../api";
import {
  chipCount,
  visibleMemoryChips,
  type MemoryChipId,
} from "./record-kinds";

export type MemorySearchBarProps = {
  readonly query: string;
  readonly chip: MemoryChipId;
  readonly counts: readonly KindCount[];
  readonly onQuery: (value: string) => void;
  readonly onChip: (id: MemoryChipId) => void;
};

/**
 * Search field and type chips with counts.
 */
export function MemorySearchBar(props: MemorySearchBarProps) {
  return (
    <View class="gap-2">
      <View class="h-8 w-full flex-row items-center gap-2 pl-[11px] pr-2.5 rounded-(--radius) border border-input bg-card focus-within:outline-2 focus-within:outline-ring">
        <Icon name="search" size={14} color="fg-3" decorative />
        <TextInput
          testID="memory-search"
          value={props.query}
          onChange={props.onQuery}
          placeholder="Search memory"
          accessibilityLabel="Search memory"
          returnKeyType="search"
          class="flex-1 min-w-0 h-8 px-0 border-none bg-transparent text-[14px] focus-visible:outline-none"
        />
      </View>
      <View
        testID="memory-type-chips"
        accessibilityLabel="Filter by type"
        class="flex-row flex-wrap gap-1.5"
      >
        {visibleMemoryChips(props.query).map((item) => (
          <Chip
            testID={`memory-chip-${item.id}`}
            label={item.label}
            icon={item.icon}
            value={String(chipCount(item, props.counts))}
            selected={props.chip === item.id}
            onPress={() => props.onChip(item.id)}
          />
        ))}
      </View>
    </View>
  );
}
