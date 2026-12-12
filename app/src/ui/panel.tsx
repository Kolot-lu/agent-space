import type { JSX } from "nsh";
import { View } from "nsh";

export type PanelProps = {
  readonly children?: JSX.Element;
  readonly testID?: string;
  readonly class?: string;
  /** Raised card with a light shadow. */
  readonly elevated?: boolean;
};

/**
 * Flat surface with hairline border and panel radius from tokens.
 */
export function Panel(props: PanelProps) {
  return (
    <View
      testID={props.testID}
      class={[
        "bg-card border border-border rounded-(--radius-panel)",
        props.elevated ? "shadow-sm" : "",
        props.class ?? "",
      ].join(" ")}
    >
      {props.children}
    </View>
  );
}
