import { Scroll, Text, View } from "nsh";
import type { CheckKind } from "../../generated";
import { Button, IconButton, SelectField, TextInput } from "../../ui";
import {
  DAEMON_CHECKS,
  MAX_RULE_CHECKS,
  checkKindHint,
  checkKindOptions,
} from "./rules-check-copy";
import type { CheckDraft } from "./rules-checks";
import type { RulesController } from "./rules-controller";
import {
  RULES_DIALOG_FORM,
  RulesDialog,
  RulesDialogFooter,
  RulesDialogTitle,
} from "./rules-dialog";

export type RulesChecksViewProps = {
  readonly controller: RulesController;
};

/**
 * Edit checks sheet: kind, reference or daemon picker, add / remove, save.
 */
export function RulesChecksView(props: RulesChecksViewProps) {
  const controller = props.controller;
  const drafts = () => controller.checkDrafts();
  const atCap = () => drafts().length >= MAX_RULE_CHECKS;
  return (
    <RulesDialog
      open={controller.checksOpen()}
      label="Edit checks"
      class={`${RULES_DIALOG_FORM} max-h-[86%]`}
      onClose={() => controller.closeChecks()}
    >
      <View testID="rules-checks-sheet" class="gap-0">
        <RulesDialogTitle
          title="Edit checks"
          hint="Each row is one check that enforces this rule."
          error={controller.checksError()}
          errorTestID="rules-checks-error"
        />
        <Scroll class="max-h-[420px] px-[18px] pt-2" contentClass="gap-3 pb-2">
          <Each of={[...drafts()]} key={(row: CheckDraft) => row.id}>
            {(row, index) => (
              <CheckRow
                controller={controller}
                draft={row()}
                index={index()}
                last={index() === drafts().length - 1}
              />
            )}
          </Each>
        </Scroll>
        <View class="flex-row items-center gap-2 px-[18px] pb-3.5">
          <Button
            label="Add check"
            size="sm"
            icon="plus"
            testID="rules-checks-add"
            disabled={atCap()}
            onPress={() => controller.addCheckRow()}
          />
          <If when={atCap()}>
            <Text
              testID="rules-checks-cap"
              class="text-[12px] leading-[16px] text-muted-foreground"
            >
              {`Up to ${MAX_RULE_CHECKS} checks.`}
            </Text>
          </If>
        </View>
        <RulesDialogFooter
          cancelTestID="rules-checks-cancel"
          onCancel={() => controller.closeChecks()}
          saveLabel="Save"
          saveTestID="rules-checks-save"
          busy={controller.checksBusy()}
          onSave={() => void controller.submitChecks()}
        />
      </View>
    </RulesDialog>
  );
}

function CheckRow(props: {
  readonly controller: RulesController;
  readonly draft: CheckDraft;
  readonly index: number;
  readonly last: boolean;
}) {
  const hint = () => checkKindHint(props.draft.kind);
  const daemon = () => props.draft.kind === "daemon";
  return (
    <View testID={`rules-check-row-${props.index}`} class="gap-1.5">
      <View class="flex-row items-end gap-2">
        <View class="w-[148px] flex-none">
          <SelectField
            testID={`rules-check-kind-${props.index}`}
            label="Kind"
            value={props.draft.kind}
            options={checkKindOptions()}
            onChange={(value) =>
              props.controller.setCheckDraftKind(
                props.draft.id,
                value as CheckKind,
              )
            }
          />
        </View>
        <If
          when={daemon()}
          else={
            <View class="flex-1 min-w-0 gap-1">
              <Text class="text-[12px] leading-[16px] text-muted-foreground">
                Reference
              </Text>
              <TextInput
                accessibilityLabel="Reference"
                testID={`rules-check-ref-${props.index}`}
                value={props.draft.reference}
                autoCapitalize="none"
                class="h-8 font-mono"
                onChange={(value) =>
                  props.controller.patchCheckDraft(props.draft.id, {
                    reference: value,
                  })
                }
                onSubmit={() => {
                  if (props.last) {
                    void props.controller.submitChecks();
                  }
                }}
              />
            </View>
          }
        >
          <View class="flex-1 min-w-0">
            <SelectField
              testID={`rules-check-daemon-${props.index}`}
              label="Check"
              value={props.draft.reference}
              options={[...DAEMON_CHECKS]}
              onChange={(value) =>
                props.controller.patchCheckDraft(props.draft.id, {
                  reference: value,
                })
              }
            />
          </View>
        </If>
        <IconButton
          icon="x"
          size="sm"
          accessibilityLabel="Remove check"
          testID={`rules-check-remove-${props.index}`}
          onPress={() => props.controller.removeCheckRow(props.draft.id)}
        />
      </View>
      <If when={hint() !== ""}>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          {hint()}
        </Text>
      </If>
    </View>
  );
}
