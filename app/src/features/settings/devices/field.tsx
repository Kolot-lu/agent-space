import { Text, View } from "nsh";
import { TextInput } from "../../../ui";

export type FieldProps = {
  readonly label: string;
  readonly testID: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly placeholder?: string;
  readonly hint?: string;
  readonly disabled?: boolean;
  readonly class?: string;
};

/** Label above a text input, with an optional muted hint below. */
export function Field(props: FieldProps) {
  return (
    <View class={["gap-1 min-w-0", props.class ?? "flex-1"].join(" ")}>
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      <TextInput
        testID={props.testID}
        accessibilityLabel={props.label}
        value={props.value}
        placeholder={props.placeholder}
        disabled={props.disabled}
        autoCapitalize="none"
        onChange={props.onChange}
      />
      <If when={props.hint != null}>
        <Text class="text-[11.5px] leading-[15px] text-fg-3">{props.hint ?? ""}</Text>
      </If>
    </View>
  );
}
