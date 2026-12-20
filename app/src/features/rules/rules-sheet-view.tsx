import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import type { RuleIssue } from "../../generated";
import { Button, Chip, SelectField, TextInput } from "../../ui";
import type { RulesController } from "./rules-controller";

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
    <Dialog
      open={controller.sheetOpen()}
      animation="fade"
      accessibilityLabel={title()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeSheet();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[520px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="rules-sheet" class="gap-0">
        <View class="px-[18px] pt-4 pb-1.5 gap-1">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            {title()}
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            Title is the rule in one line. Scope decides which tasks receive it.
          </Text>
        </View>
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
                  <IssueLine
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
        <View class="flex-row justify-end gap-2 px-[18px] py-3 border-t border-border">
          <Button
            label="Cancel"
            testID="rules-sheet-cancel"
            onPress={() => controller.closeSheet()}
          />
          <Button
            label={controller.sheetMode() === "approve" ? "Approve" : "Save"}
            variant="primary"
            testID="rules-sheet-save"
            busy={controller.busy()}
            onPress={() => void controller.submitSheet()}
          />
        </View>
      </View>
    </Dialog>
  );
}

function IssueLine(props: {
  readonly issue: RuleIssue;
  readonly onOpen: () => void;
}) {
  const label = () =>
    props.issue.kind === "conflict"
      ? `Possible conflict with “${props.issue.other_title}”`
      : `Possible duplicate of “${props.issue.other_title}”`;
  return (
    <View class="gap-1">
      <Chip label={label()} tone="warning" wrap />
      <Button
        label={`Open “${props.issue.other_title}”`}
        size="sm"
        variant="link"
        testID={`rules-issue-${props.issue.other}`}
        onPress={props.onOpen}
      />
    </View>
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
