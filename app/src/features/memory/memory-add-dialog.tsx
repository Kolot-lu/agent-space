import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import type { MemoryKind } from "../../api";
import { Button, SelectField, TextInput } from "../../ui";
import { ADD_RECORD_KINDS } from "./record-kinds";
import type { RecordsController } from "./records-controller";

export type MemoryAddDialogProps = {
  readonly controller: RecordsController;
};

/**
 * Dialog to write a Decision, Fact or Known issue.
 */
export function MemoryAddDialog(props: MemoryAddDialogProps) {
  const controller = props.controller;
  const draft = () => controller.addDraft();
  const errors = () => controller.addErrors();
  return (
    <Dialog
      open={controller.addOpen()}
      animation="fade"
      accessibilityLabel="Add record"
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeAdd();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[460px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="memory-add-dialog" class="gap-0">
        <View class="px-[18px] pt-4 pb-1.5 gap-1">
          <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
            Add record
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            Decisions, facts and known issues that every agent can search.
          </Text>
        </View>
        <View class="px-[18px] pt-2 pb-3.5 gap-3">
          <SelectField
            testID="memory-add-kind"
            label="Kind"
            value={draft().kind}
            options={ADD_RECORD_KINDS}
            onChange={(value) =>
              controller.patchAdd({ kind: value as MemoryKind })
            }
          />
          <If when={errors().kind != null}>
            <Text testID="memory-add-kind-error" class="text-[12px] text-destructive">
              {errors().kind ?? ""}
            </Text>
          </If>
          <Field
            label="Title"
            testID="memory-add-title"
            value={draft().title}
            error={errors().title}
            onChange={(title) => controller.patchAdd({ title })}
          />
          <Field
            label="Body"
            testID="memory-add-body"
            value={draft().body}
            error={errors().body}
            multiline
            onChange={(body) => controller.patchAdd({ body })}
          />
          <Field
            label="Tags"
            testID="memory-add-tags"
            value={draft().tags}
            error={errors().tags}
            placeholder="auth, billing"
            onChange={(tags) => controller.patchAdd({ tags })}
          />
          <If when={controller.addSubmitError() != null}>
            <Text testID="memory-add-submit-error" class="text-[12px] text-destructive">
              {controller.addSubmitError() ?? ""}
            </Text>
          </If>
        </View>
        <View class="flex-row justify-end gap-2 px-[18px] py-3 border-t border-border">
          <Button
            label="Cancel"
            testID="memory-add-cancel"
            onPress={() => controller.closeAdd()}
          />
          <Button
            label="Add record"
            variant="primary"
            testID="memory-add-submit"
            busy={controller.saving()}
            onPress={() => void controller.submitAdd()}
          />
        </View>
      </View>
    </Dialog>
  );
}

function Field(props: {
  readonly label: string;
  readonly testID: string;
  readonly value: string;
  readonly error?: string;
  readonly placeholder?: string;
  readonly multiline?: boolean;
  readonly onChange: (value: string) => void;
}) {
  return (
    <View class="gap-1">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">
        {props.label}
      </Text>
      <TextInput
        testID={props.testID}
        value={props.value}
        onChange={props.onChange}
        placeholder={props.placeholder}
        accessibilityLabel={props.label}
        multiline={props.multiline}
        autoCapitalize={props.multiline === true ? "sentences" : "none"}
        class={props.multiline === true ? "h-[72px] min-h-[72px]" : ""}
      />
      <If when={props.error != null && props.error !== ""}>
        <Text
          testID={`${props.testID}-error`}
          class="text-[12px] text-destructive"
        >
          {props.error ?? ""}
        </Text>
      </If>
    </View>
  );
}
