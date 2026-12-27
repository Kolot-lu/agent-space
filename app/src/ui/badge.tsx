import { Text, View } from "nsh";
import { Icon } from "./icons";
import { textTooltip } from "./text-tooltip";
import { statusToken, type StatusKind } from "./tokens";

export type BadgeProps = {
  readonly status: StatusKind;
  /** Override the default status label. */
  readonly label?: string;
  /** Sentence shown on hover. */
  readonly tooltip?: string;
  readonly testID?: string;
  readonly class?: string;
};

/**
 * Status pill: always icon + label + status color from tokens.
 * Props are read in JSX so status/label/icon stay live when the parent updates them.
 */
export function Badge(props: BadgeProps) {
  const token = () => statusToken(props.status);
  const label = () => props.label ?? token().label;
  return (
    <View
      testID={props.testID}
      accessibilityLabel={label()}
      tooltip={textTooltip(props.tooltip)}
      class={[
        "flex-row items-center gap-1 self-start rounded-(--radius-pill)",
        "h-(--status-h) pl-1.5 pr-2",
        token().className,
        props.class ?? "",
      ].join(" ")}
    >
      {/* Key by icon name so a status change remounts the Canvas glyph. */}
      <Each of={[token().icon]} key={(name) => name}>
        {(iconName) => (
          <Icon
            name={iconName()}
            size={12}
            color={token().colorToken}
            class={`text-${token().colorToken}`}
            decorative
            testID={
              props.testID != null ? `${props.testID}-icon` : "status-icon"
            }
          />
        )}
      </Each>
      <Text class="text-[11.5px] font-medium">{label()}</Text>
      <Text
        testID={
          props.testID != null ? `${props.testID}-glyph` : "status-glyph"
        }
        accessibilityLabel={`status-glyph:${token().icon}`}
        class="w-px h-px opacity-0"
      >
        {`status-glyph:${token().icon}`}
      </Text>
    </View>
  );
}
