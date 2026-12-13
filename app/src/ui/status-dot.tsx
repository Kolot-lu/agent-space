import { View } from "nsh";

export type StatusDotProps = {
  /** Theme background class for the dot (e.g. `bg-s-run`). */
  readonly toneClass: string;
  /** Spoken status word; never colour alone. */
  readonly accessibilityLabel: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Tiny status indicator. Always paired with an accessibility label.
 */
export function StatusDot(props: StatusDotProps) {
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      class={[
        "w-2 h-2 rounded-full flex-none mx-0.5",
        props.toneClass,
        props.class ?? "",
      ].join(" ")}
    />
  );
}
