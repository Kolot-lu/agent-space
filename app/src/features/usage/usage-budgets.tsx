import { Text, View } from "nsh";
import type { BudgetStatusDto, Project, Task } from "../../generated";
import { Banner, Button, EmptyState, Panel, ProgressBar } from "../../ui";
import {
  bannerCopy,
  budgetRowTitle,
  budgetTone,
  budgetUsedLabel,
  budgetValueClass,
  firstAlertBudget,
} from "./usage-copy";

export type UsageBudgetsProps = {
  readonly statuses: readonly BudgetStatusDto[];
  readonly projects: readonly Project[];
  readonly tasks: readonly Task[];
  readonly onAdd: () => void;
  readonly onEdit: (status: BudgetStatusDto) => void;
  readonly onDelete: (id: string) => void;
};

/** Standing token budgets with Warning/Exceeded styling from `level`. */
export function UsageBudgets(props: UsageBudgetsProps) {
  const alert = () => firstAlertBudget(props.statuses);
  return (
    <View testID="usage-budgets" class="w-full gap-2">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">
          Budgets
        </Text>
        <Button
          label="Add budget"
          size="sm"
          testID="usage-budget-add"
          onPress={props.onAdd}
        />
      </View>
      <If when={alert()}>
        {(status) => (
          <Banner
            testID="usage-budget-banner"
            tone={status().level === "exceeded" ? "fail" : "warn"}
            actions={
              <Button
                label="Raise budget"
                size="sm"
                testID="usage-budget-raise"
                onPress={() => props.onEdit(status())}
              />
            }
          >
            <Text class="text-[13px] text-foreground">
              {bannerCopy(status(), props.projects, props.tasks)}
            </Text>
          </Banner>
        )}
      </If>
      <If when={props.statuses.length === 0}>
        <EmptyState
          testID="usage-budgets-empty"
          title="No budgets yet."
        />
      </If>
      <If when={props.statuses.length > 0}>
        <Panel class="px-3.5 py-1">
          <Each
            of={[...props.statuses]}
            key={(status: BudgetStatusDto) => status.budget.id}
          >
            {(status) => (
              <BudgetRow
                status={status}
                projects={props.projects}
                tasks={props.tasks}
                onEdit={props.onEdit}
                onDelete={props.onDelete}
              />
            )}
          </Each>
        </Panel>
      </If>
    </View>
  );
}

function BudgetRow(props: {
  readonly status: () => BudgetStatusDto;
  readonly projects: readonly Project[];
  readonly tasks: readonly Task[];
  readonly onEdit: (status: BudgetStatusDto) => void;
  readonly onDelete: (id: string) => void;
}) {
  const id = () => props.status().budget.id;
  return (
    <View
      testID={`usage-budget-row-${id()}`}
      class="w-full flex-row items-center gap-3 py-2 border-b border-border"
    >
      <Text
        testID={`usage-budget-title-${id()}`}
        class="w-[220px] shrink-0 text-[12px] text-foreground"
      >
        {budgetRowTitle(props.status(), props.projects, props.tasks)}
      </Text>
      <View class="flex-1 min-w-0">
        <ProgressBar
          value={Math.min(100, props.status().percent)}
          thick
          tone={budgetTone(props.status().level)}
          testID={`usage-budget-bar-${id()}`}
          accessibilityLabel={budgetUsedLabel(props.status())}
        />
      </View>
      <Text
        testID={`usage-budget-value-${id()}`}
        class={budgetValueClass(props.status().level)}
      >
        {budgetUsedLabel(props.status())}
      </Text>
      <Button
        label="Edit"
        size="sm"
        testID={`usage-budget-edit-${id()}`}
        onPress={() => props.onEdit(props.status())}
      />
      <Button
        label="Delete"
        size="sm"
        variant="dangerOutline"
        testID={`usage-budget-delete-${id()}`}
        onPress={() => props.onDelete(id())}
      />
    </View>
  );
}
