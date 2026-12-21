import { Text, View } from "nsh";
import type { Project, Task } from "../../generated";
import { AppDialog, Button, SelectField, TextInput } from "../../ui";
import { FieldError } from "../settings/field-error";
import {
  PERIOD_OPTIONS,
  SCOPE_KIND_OPTIONS,
} from "./usage-copy";
import type { BudgetDraft, UsageController } from "./usage-controller";

export type UsageEditorProps = {
  readonly controller: UsageController;
  readonly projects: readonly Project[];
  readonly tasks: readonly Task[];
};

/** Create or edit a standing token budget. */
export function UsageEditor(props: UsageEditorProps) {
  const draft = () => props.controller.draft();
  return (
    <AppDialog
      open={props.controller.editorOpen()}
      animation="fade"
      accessibilityLabel="Budget"
      onOpenChange={({ open }) => {
        if (!open) {
          props.controller.closeEditor();
        }
      }}
      class="m-auto w-[440px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-sm"
    >
      <View testID="usage-editor" class="gap-3 p-4">
        <Text class="text-[15px] font-semibold text-foreground">Budget</Text>
        <SelectField
          testID="usage-editor-scope"
          label="Scope"
          value={draft().kind}
          options={[...SCOPE_KIND_OPTIONS]}
          onChange={(value) =>
            props.controller.patchDraft({
              kind: value as BudgetDraft["kind"],
            })
          }
        />
        <If when={draft().kind === "project" || draft().kind === "role"}>
          <SelectField
            testID="usage-editor-project"
            label="Project"
            value={draft().projectId === "" ? null : draft().projectId}
            options={props.projects.map((project) => ({
              value: project.id,
              label: project.name,
            }))}
            placeholder="Choose a project"
            onChange={(value) =>
              props.controller.patchDraft({ projectId: value, role: "" })
            }
          />
        </If>
        <If when={draft().kind === "role"}>
          <SelectField
            testID="usage-editor-role"
            label="Role"
            value={draft().role === "" ? null : draft().role}
            options={props.controller.roles().map((role) => ({
              value: role,
              label: role,
            }))}
            placeholder="Choose a role"
            onChange={(value) => props.controller.patchDraft({ role: value })}
          />
        </If>
        <If when={draft().kind === "task"}>
          <SelectField
            testID="usage-editor-task"
            label="Task"
            value={draft().taskId === "" ? null : draft().taskId}
            options={props.tasks.map((task) => ({
              value: task.id,
              label: task.title,
            }))}
            placeholder="Choose a task"
            onChange={(value) => props.controller.patchDraft({ taskId: value })}
          />
        </If>
        <SelectField
          testID="usage-editor-period"
          label="Period"
          value={draft().period}
          options={[...PERIOD_OPTIONS]}
          onChange={(value) =>
            props.controller.patchDraft({
              period: value as BudgetDraft["period"],
            })
          }
        />
        <View class="gap-1">
          <Text class="text-[12px] text-muted-foreground">Max tokens</Text>
          <TextInput
            testID="usage-editor-max"
            accessibilityLabel="Max tokens"
            value={draft().maxTokens}
            onChange={(value) =>
              props.controller.patchDraft({ maxTokens: value })
            }
          />
          <FieldError
            testID="usage-editor-max-error"
            message={props.controller.maxError()}
          />
        </View>
        <FieldError
          testID="usage-editor-save-error"
          message={props.controller.saveError()}
        />
        <View class="flex-row justify-end gap-2 pt-1">
          <Button
            label="Cancel"
            testID="usage-editor-cancel"
            onPress={() => props.controller.closeEditor()}
          />
          <Button
            label="Save"
            variant="primary"
            testID="usage-editor-save"
            onPress={() => {
              void props.controller.submitEditor();
            }}
          />
        </View>
      </View>
    </AppDialog>
  );
}
