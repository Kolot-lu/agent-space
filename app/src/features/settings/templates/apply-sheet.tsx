import { Scroll, Text, View } from "nsh";
import { Button, Icon, LoadingIndicator, SelectField, type IconName } from "../../../ui";
import type { Project } from "../../../generated";
import type { TemplateChangeDto, TemplateItemKindDto } from "../../../generated";
import {
  ArchiveDialog,
  ArchiveDialogFooter,
  ArchiveDialogTitle,
  ArchiveError,
} from "../data/archive-dialog";
import type { ApplyController } from "./apply-controller";
import { applyLabel, changeMark, changeText, previewSummary, type ChangeMark } from "./model";

export const APPLY_DIALOG_CLASS =
  "mx-auto mb-auto mt-[52px] w-[600px] max-w-[94%] max-h-[88%] rounded-b-(--radius-panel) bg-card border border-border shadow-lg";

export type ApplySheetProps = {
  readonly controller: ApplyController;
  readonly projects: () => readonly Project[];
};

const MARK_CLASS: Record<ChangeMark, string> = {
  "+": "text-add",
  "~": "text-s-wait",
  "=": "text-fg-3",
};

const KIND_ICON: Record<TemplateItemKindDto, IconName> = {
  role: "user",
  rule: "list",
  mcp_server: "terminal",
  skill: "book",
  autonomy: "sliders",
};

/** Apply sheet: dry-run list of + / ~ / = lines, then the result of applying. */
export function ApplySheet(props: ApplySheetProps) {
  const c = props.controller;
  return (
    <ArchiveDialog
      open={c.phase() !== "closed"}
      label="Apply template"
      class={APPLY_DIALOG_CLASS}
      onClose={() => c.close()}
    >
      <View testID="apply-sheet">
        <ArchiveDialogTitle
          title={`Apply “${c.templateName()}” to ${c.projectName() || "a project"}`}
          hint={
            c.phase() === "result"
              ? "Here is what changed in the project."
              : "Preview of what changes. Applied as one changeset; undo it any time in Change history."
          }
        />
        <If when={c.phase() === "preview"}>
          <PreviewStep controller={c} projects={props.projects} />
        </If>
        <If when={c.phase() === "result"}>
          <ResultStep controller={c} />
        </If>
      </View>
    </ArchiveDialog>
  );
}

function PreviewStep(props: ApplySheetProps) {
  const c = props.controller;
  return (
    <View>
      <View class="px-[18px] pt-2 pb-1 gap-2.5">
        <ArchiveError id="apply-error" message={c.error} />
        <If when={props.projects().length > 1}>
          <SelectField
            label="Project"
            testID="apply-project"
            value={c.projectId()}
            options={props.projects().map((project) => ({ value: project.id, label: project.name }))}
            onChange={(id) => {
              void c.chooseProject(id);
            }}
          />
        </If>
        <If when={c.busy() && c.preview() == null}>
          <LoadingIndicator label="Reading the template…" testID="apply-loading" />
        </If>
        <If when={c.preview() != null}>
          <Scroll class="max-h-[360px] rounded-(--radius) border border-border">
            <View testID="apply-changes">
              <Each of={c.preview()!.changes} key={(change) => `${change.kind}:${change.label}`}>
                {(change) => <ChangeRow change={change()} />}
              </Each>
            </View>
          </Scroll>
          <Missing names={c.preview()!.missing_secrets} />
        </If>
      </View>
      <ArchiveDialogFooter note={c.preview() == null ? "" : previewSummary(c.preview()!)}>
        <Button label="Cancel" testID="apply-cancel" onPress={() => c.close()} />
        <Button
          label={applyLabel(c.preview())}
          variant="primary"
          testID="apply-confirm"
          busy={c.busy() && c.preview() != null}
          disabled={(c.preview()?.added ?? 0) === 0 || c.busy()}
          onPress={() => {
            void c.apply();
          }}
        />
      </ArchiveDialogFooter>
    </View>
  );
}

function ChangeRow(props: { readonly change: TemplateChangeDto }) {
  const skipped = props.change.op !== "add";
  const mark = changeMark(props.change);
  return (
    <View class="flex-row items-center gap-2.5 px-3 py-2 border-b border-border">
      <Icon name={KIND_ICON[props.change.kind]} size={14} color={skipped ? "fg-3" : "muted-foreground"} decorative />
      <Text class={`w-[14px] text-[13px] font-mono font-bold ${MARK_CLASS[mark]}`}>{mark}</Text>
      <Text class={`flex-1 text-[13px] ${skipped ? "text-fg-3" : "text-foreground"}`}>
        {changeText(props.change)}
      </Text>
      <Text class="text-[12px] text-fg-3">{props.change.note}</Text>
    </View>
  );
}

function Missing(props: { readonly names: readonly string[] }) {
  return (
    <If when={props.names.length > 0}>
      <View class="flex-row items-center gap-1.5 pb-2">
        <Icon name="key" size={12} color="s-wait" decorative />
        <Text testID="apply-missing" class="flex-1 text-[12px] text-muted-foreground">
          {`Needs ${props.names.join(", ")} after applying: add the secret${props.names.length === 1 ? "" : "s"} in Secrets.`}
        </Text>
      </View>
    </If>
  );
}

function ResultStep(props: { readonly controller: ApplyController }) {
  const c = props.controller;
  const report = () => c.report();
  return (
    <View>
      <View testID="apply-result" class="px-[18px] pt-2 pb-4 gap-2.5">
        <View class="flex-row items-center gap-2">
          <Icon name="check-circle" size={16} color="s-done" decorative />
          <Text class="text-[13px] font-semibold text-foreground">
            {() => `${report()?.applied ?? 0} applied · ${report()?.pending ?? 0} waiting for your approval · ${report()?.skipped ?? 0} skipped`}
          </Text>
        </View>
        <Each of={report()?.failed ?? []} key={(line) => line}>
          {(line) => (
            <View class="flex-row items-center gap-1.5">
              <Icon name="x-circle" size={12} color="s-fail" decorative />
              <Text class="flex-1 text-[12px] text-foreground">{line()}</Text>
            </View>
          )}
        </Each>
        <Each of={report()?.missing_secrets ?? []} key={(name) => name}>
          {(name) => (
            <View class="flex-row items-center gap-1.5">
              <Icon name="key" size={12} color="s-wait" decorative />
              <Text class="flex-1 text-[12px] text-foreground">{`needs secret ${name()}`}</Text>
            </View>
          )}
        </Each>
      </View>
      <ArchiveDialogFooter>
        <Button label="Done" variant="primary" testID="apply-done" onPress={() => c.close()} />
      </ArchiveDialogFooter>
    </View>
  );
}
