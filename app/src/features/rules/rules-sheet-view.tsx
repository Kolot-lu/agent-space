import { Text, View } from "nsh";
import { SelectField, TextInput } from "../../ui";
import type { RulesController } from "./rules-controller";
import {
  RULES_DIALOG_FORM,
  RulesDialog,
  RulesDialogFooter,
  RulesDialogTitle,
} from "./rules-dialog";
import { RuleIssueLine } from "./rules-issue";

export type RulesSheetViewProps = {
  readonly controller: RulesController;
};

/**
 * Add / edit sheet: title, body, scope, tags, live CheckRule hits.
 */
export function RulesSheetView(props: RulesSheetViewProps) {
  const controller = props.controller;
  const draft = () => controller.draft();
  const title = () =>
    controller.sheetMode() === "add"
      ? "Add rule"
      : controller.sheetMode() === "approve"
        ? "Edit and approve"
        : "Edit rule";
  const modules = () =>
    controller
      .nodes()
      .filter((node) => node.kind === "module")
      .map((node) => ({ value: node.id, label: node.title }));
  const roles = () =>
    controller.roles().map((role) => ({ value: role, label: role }));
  return (
    <RulesDialog
      open={controller.sheetOpen()}
      label={title()}
      class={RULES_DIALOG_FORM}
      onClose={() => controller.closeSheet()}
    >
      <View testID="rules-sheet" class="gap-0">
        <RulesDialogTitle
          title={title()}
          hint="Title is the rule in one line. Scope decides which tasks receive it."
        />
        <View class="px-[18px] pt-2 pb-3.5 gap-3">
          <Field
            label="Title"
            testID="rules-sheet-title"
            value={draft().title}
            onChange={(value) => controller.patchDraft({ title: value })}
          />
          <Field
            label="Body"
            testID="rules-sheet-body"
            value={draft().body}
            multiline
            onChange={(value) => controller.patchDraft({ body: value })}
          />
          <SelectField
            testID="rules-sheet-scope"
            label="Scope"
            value={draft().scopeKind}
            options={[
              { value: "project", label: "Whole project" },
              { value: "role", label: "Role" },
              { value: "module", label: "Module" },
              { value: "glob", label: "File glob" },
            ]}
            onChange={(value) =>
              controller.patchDraft({
                scopeKind: value as "project" | "role" | "module" | "glob",
              })
            }
          />
          <If when={draft().scopeKind === "role"}>
            <SelectField
              testID="rules-sheet-role"
              label="Role"
              value={draft().role === "" ? null : draft().role}
              options={roles()}
              placeholder="Choose a role"
              onChange={(value) => controller.patchDraft({ role: value })}
            />
          </If>
          <If when={draft().scopeKind === "module"}>
            <SelectField
              testID="rules-sheet-module"
              label="Module"
              value={draft().moduleId === "" ? null : draft().moduleId}
              options={modules()}
              placeholder="Choose a module"
              onChange={(value) => controller.patchDraft({ moduleId: value })}
            />
          </If>
          <If when={draft().scopeKind === "glob"}>
            <Field
              label="File glob"
              testID="rules-sheet-glob"
              value={draft().glob}
              placeholder="crates/**"
              onChange={(value) => controller.patchDraft({ glob: value })}
            />
          </If>
          <Field
            label="Tags"
            testID="rules-sheet-tags"
            value={draft().tags}
            placeholder="code, git"
            onChange={(value) => controller.patchDraft({ tags: value })}
          />
          <If when={controller.issues().length > 0}>
            <View testID="rules-sheet-issues" class="gap-1.5">
              <Each of={[...controller.issues()]}>
                {(issue) => (
                  <RuleIssueLine
                    issue={issue()}
                    onOpen={() => controller.openIssue(issue().other)}
                  />
                )}
              </Each>
            </View>
          </If>
          <If when={controller.submitError() != null}>
            <Text
              testID="rules-sheet-error"
              class="text-[12px] text-destructive"
            >
              {controller.submitError() ?? ""}
            </Text>
          </If>
        </View>
        <RulesDialogFooter
          cancelTestID="rules-sheet-cancel"
          onCancel={() => controller.closeSheet()}
          saveLabel={controller.sheetMode() === "approve" ? "Approve" : "Save"}
          saveTestID="rules-sheet-save"
          busy={controller.busy()}
          onSave={() => void controller.submitSheet()}
        />
      </View>
    </RulesDialog>
  );
}

function Field(props: {
  readonly label: string;
  readonly testID: string;
  readonly value: string;
  readonly placeholder?: string;
  readonly multiline?: boolean;
  readonly onChange: (value: string) => void;
}) {
  const tall = props.multiline === true;
  return (
    <View class={tall ? "gap-1.5" : "gap-1"}>
      <Text class="text-[12px] leading-[16px] font-medium text-foreground">
        {props.label}
      </Text>
      <TextInput
        accessibilityLabel={props.label}
        testID={props.testID}
        value={props.value}
        placeholder={props.placeholder}
        multiline={tall}
        autoCapitalize={tall ? "sentences" : "none"}
        class={tall ? "h-20 min-h-20" : "h-8"}
        onChange={props.onChange}
      />
    </View>
  );
}
