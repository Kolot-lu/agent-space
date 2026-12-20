import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { Button, TextInput } from "../../ui";
import type { RulesController } from "./rules-controller";

export type RulesReasonProps = {
  readonly controller: RulesController;
};

/**
 * Optional reason when rejecting a proposal or retiring a rule.
 */
export function RulesReason(props: RulesReasonProps) {
  const controller = props.controller;
  const title = () =>
    controller.reasonKind() === "reject" ? "Reject rule" : "Retire rule";
  return (
    <Dialog
      open={controller.reasonOpen()}
      animation="fade"
      accessibilityLabel={title()}
      onOpenChange={({ open: next }) => {
        if (!next) {
          controller.closeReason();
        }
      }}
      backdropClass="bg-foreground/40"
      class="m-auto w-[420px] max-w-[92%] rounded-(--radius-panel) bg-card border border-border shadow-lg"
    >
      <View testID="rules-reason" class="gap-3 px-[18px] py-4">
        <Text class="text-[15px] leading-[20px] font-semibold text-foreground">
          {title()}
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          A reason is optional. The coordinator sees it.
        </Text>
        <TextInput
          testID="rules-reason-text"
          value={controller.reasonText()}
          onChange={(value) => controller.reasonText.set(value)}
          accessibilityLabel="Reason"
          placeholder="Optional reason"
        />
        <View class="flex-row justify-end gap-2">
          <Button
            label="Cancel"
            testID="rules-reason-cancel"
            onPress={() => controller.closeReason()}
          />
          <Button
            label={controller.reasonKind() === "reject" ? "Reject" : "Retire"}
            variant="dangerOutline"
            testID="rules-reason-submit"
            busy={controller.busy()}
            onPress={() => void controller.submitReason()}
          />
        </View>
      </View>
    </Dialog>
  );
}
