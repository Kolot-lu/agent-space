import { Input } from "nsh/base";

export type TextInputProps = {
  readonly value?: string;
  readonly defaultValue?: string;
  readonly placeholder?: string;
  readonly onChange?: (value: string) => void;
  readonly onSubmit?: (text: string) => void;
  readonly disabled?: boolean;
  readonly readonly?: boolean;
  readonly masked?: boolean;
  readonly autoFocus?: boolean;
  readonly multiline?: boolean;
  readonly testID?: string;
  readonly class?: string;
  readonly accessibilityLabel?: string;
  readonly returnKeyType?: "default" | "done" | "go" | "next" | "search" | "send";
  readonly autoCorrect?: boolean;
  readonly autoCapitalize?: "none" | "sentences" | "words" | "characters";
  readonly onBlur?: () => void;
  readonly onFocus?: () => void;
};

/**
 * Single-line (or multiline) field: 28 px, control radius, hairline border.
 */
export function TextInput(props: TextInputProps) {
  return (
    <Input
      value={props.value}
      defaultValue={props.defaultValue}
      placeholder={props.placeholder}
      onChange={({ value }) => props.onChange?.(value)}
      onSubmit={({ text }) => props.onSubmit?.(text)}
      disabled={props.disabled}
      readonly={props.readonly}
      masked={props.masked}
      autoFocus={props.autoFocus}
      multiline={props.multiline}
      autoCorrect={props.autoCorrect ?? false}
      autoCapitalize={props.autoCapitalize}
      returnKeyType={props.returnKeyType}
      onBlur={props.onBlur}
      onFocus={props.onFocus}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={[
        "h-(--control-h) px-2.5 rounded-(--radius) border border-input",
        "bg-card text-foreground text-[13px]",
        "placeholder:text-fg-3",
        "focus-visible:outline-2 focus-visible:outline-ring",
        "disabled:opacity-50",
        props.multiline ? "h-auto min-h-(--control-h) py-1.5" : "",
        props.class ?? "",
      ].join(" ")}
    />
  );
}
