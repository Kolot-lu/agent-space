import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Checkbox as NshCheckbox } from "nsh/base";

export type CheckboxProps = {
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
  readonly disabled?: boolean;
  readonly accessibilityLabel?: string;
  readonly testID?: string;
  readonly class?: string;
  readonly children?: JSX.Element;
};

/**
 * Styled checkbox (design `.cb`): 16 px box, accent when checked.
 */
export function Checkbox(props: CheckboxProps) {
  return (
    <NshCheckbox
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      onChange={({ checked }) => props.onChange(checked)}
      class={[
        "flex-row items-center gap-2.5",
        props.disabled === true ? "opacity-50" : "",
        props.class ?? "",
      ].join(" ")}
      indicatorClass={[
        "size-4 flex-none items-center justify-center rounded-[4px]",
        "border border-border bg-card",
        "checked:border-primary checked:bg-primary",
      ].join(" ")}
      indicator={
        <View class="items-center justify-center">
          <If when={props.checked}>
            <Text class="text-[10px] leading-[10px] font-bold text-primary-foreground">
              ✓
            </Text>
          </If>
        </View>
      }
    >
      {props.children}
    </NshCheckbox>
  );
}
