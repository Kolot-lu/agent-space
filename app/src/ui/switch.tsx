import { Switch as NshSwitch } from "nsh/base";

export type SwitchProps = {
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
  readonly disabled?: boolean;
  readonly accessibilityLabel: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Styled switch (design `.switch`): 28×16 track, accent when on.
 */
export function Switch(props: SwitchProps) {
  return (
    <NshSwitch
      testID={props.testID}
      checked={props.checked}
      disabled={props.disabled === true}
      accessibilityLabel={props.accessibilityLabel}
      onChange={({ checked }) => props.onChange(checked)}
      class={[
        "flex-row items-center",
        props.class ?? "",
        props.disabled === true ? "opacity-50" : "",
      ].join(" ")}
      trackClass={[
        "w-7 h-4 flex-none rounded-full p-0.5",
        "bg-border checked:bg-primary",
        "transition-colors",
      ].join(" ")}
      thumbClass={[
        "size-3 rounded-full bg-badge-fg",
        "transition-transform checked:translate-x-3",
      ].join(" ")}
    />
  );
}
