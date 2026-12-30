import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Button, Icon, SelectField, TextInput } from "../../ui";
import type { FilterOptions, TaskFilters } from "./task-filters";
import type { FilterChip } from "./task-filters-state";

export type TaskFiltersBarProps = {
  readonly filters: TaskFilters;
  readonly options: FilterOptions;
  readonly chips?: readonly FilterChip[];
  readonly onChange: (key: keyof TaskFilters, value: string) => void;
  /** Resets one filter. */
  readonly onRemove?: (key: keyof TaskFilters) => void;
  readonly onClear?: () => void;
};

/**
 * Search, Phase / Role / Assignee / Plan node selects in the Tasks header, and the chosen
 * filters as removable chips with one Clear.
 */
export function TaskFiltersBar(props: TaskFiltersBarProps) {
  return (
    <View testID="tasks-filters" class="gap-2 items-end">
      <View class="flex-row flex-wrap items-end gap-2 justify-end">
        <View class="w-[180px]">
          <TextInput
            testID="tasks-filter-query"
            accessibilityLabel="Search tasks"
            placeholder="Search title or id"
            value={props.filters.query}
            onChange={(value) => props.onChange("query", value)}
          />
        </View>
        <View class="w-[170px]">
          <SelectField
            testID="tasks-filter-phase"
            label="Phase"
            value={props.filters.phase}
            options={[...props.options.phases]}
            onChange={(value) => props.onChange("phase", value)}
          />
        </View>
        <View class="w-[120px]">
          <SelectField
            testID="tasks-filter-role"
            label="Role"
            value={props.filters.role}
            options={[...props.options.roles]}
            onChange={(value) => props.onChange("role", value)}
          />
        </View>
        <View class="w-[140px]">
          <SelectField
            testID="tasks-filter-assignee"
            label="Assignee"
            value={props.filters.assignee}
            options={[...props.options.assignees]}
            onChange={(value) => props.onChange("assignee", value)}
          />
        </View>
        <View class="w-[150px]">
          <SelectField
            testID="tasks-filter-node"
            label="Plan node"
            value={props.filters.node}
            options={[...props.options.nodes]}
            onChange={(value) => props.onChange("node", value)}
          />
        </View>
      </View>
      <If when={(props.chips ?? []).length > 0}>
        <View testID="tasks-filter-chips" class="flex-row flex-wrap items-center gap-1.5 justify-end">
          <Each of={props.chips ?? []} key={(chip: FilterChip) => chip.key}>
            {(chip) => (
              <NshButton
                testID={`tasks-filter-chip-${chip().key}`}
                accessibilityLabel={`Remove filter ${chip().label}`}
                onPress={() => props.onRemove?.(chip().key)}
                class="flex-row items-center gap-1 rounded-(--radius-sm) bg-surface-3 px-1.5 h-[22px] hover:bg-surface-2"
              >
                <Text class="text-[11px] text-foreground">{chip().label}</Text>
                <Icon name="x" size={12} color="muted-foreground" decorative />
              </NshButton>
            )}
          </Each>
          <Button
            label="Clear"
            size="sm"
            variant="ghost"
            testID="tasks-filter-clear"
            onPress={props.onClear}
          />
        </View>
      </If>
    </View>
  );
}
