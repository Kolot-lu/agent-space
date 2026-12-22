import { View } from "nsh";
import { SelectField } from "../../ui";
import type { FilterOptions, TaskFilters } from "./task-filters";

export type TaskFiltersBarProps = {
  readonly filters: TaskFilters;
  readonly options: FilterOptions;
  readonly onChange: (key: keyof TaskFilters, value: string) => void;
};

/**
 * Phase / Role / Plan node selects in the Tasks header.
 */
export function TaskFiltersBar(props: TaskFiltersBarProps) {
  return (
    <View testID="tasks-filters" class="flex-row items-end gap-2">
      <View class="w-[170px]">
        <SelectField
          testID="tasks-filter-phase"
          label="Phase"
          value={props.filters.phase}
          options={[...props.options.phases]}
          onChange={(value) => props.onChange("phase", value)}
        />
      </View>
      <View class="w-[130px]">
        <SelectField
          testID="tasks-filter-role"
          label="Role"
          value={props.filters.role}
          options={[...props.options.roles]}
          onChange={(value) => props.onChange("role", value)}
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
  );
}
