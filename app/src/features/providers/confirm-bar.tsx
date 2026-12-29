import { Text, View } from "nsh";
import { Button } from "../../ui";

/** An action that asks "are you sure?" first. */
export type Confirm = "sign_out" | "reinstall" | "remove";

const CONFIRM_COPY: Record<Confirm, { readonly text: (name: string) => string; readonly label: string }> = {
  sign_out: {
    text: (name) => `Sign out of ${name}? Agents using it pause until you sign in again.`,
    label: "Sign out",
  },
  reinstall: {
    text: (name) => `Reinstall ${name}? The app-managed copy is replaced; your sign-in stays.`,
    label: "Reinstall",
  },
  remove: {
    text: (name) => `Remove ${name} from this computer? You can install it again later.`,
    label: "Remove",
  },
};

export type ConfirmBarProps = {
  readonly kind: Confirm;
  readonly name: string;
  readonly onYes: () => void;
  readonly onNo: () => void;
  readonly testID: string;
};

/** The question and its Yes / Cancel buttons, shared by every card that confirms. */
export function ConfirmBar(props: ConfirmBarProps) {
  const copy = CONFIRM_COPY[props.kind];
  return (
    <View testID={`${props.testID}-confirm`} class="gap-2">
      <Text class="text-[13px] leading-[18px] text-foreground">{copy.text(props.name)}</Text>
      <View class="flex-row gap-1.5">
        <Button
          label={copy.label}
          size="sm"
          variant={props.kind === "sign_out" ? "default" : "danger"}
          testID={`${props.testID}-confirm-yes`}
          onPress={props.onYes}
        />
        <Button
          label="Cancel"
          size="sm"
          variant="ghost"
          testID={`${props.testID}-confirm-no`}
          onPress={props.onNo}
        />
      </View>
    </View>
  );
}
