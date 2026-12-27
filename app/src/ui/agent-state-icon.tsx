import { View } from "nsh";
import { Icon } from "./icons";
import { textTooltip } from "./text-tooltip";
import { statusToken, type StatusKind } from "./tokens";

export type AgentStateIconProps = {
  readonly kind: StatusKind;
  /** One plain sentence: shown on hover and spoken; never colour or shape alone. */
  readonly tooltip: string;
  readonly testID?: string;
};

/** The small icon of an agent's state, the same width for every state. */
export function AgentStateIcon(props: AgentStateIconProps) {
  const token = () => statusToken(props.kind);
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.tooltip}
      tooltip={textTooltip(props.tooltip)}
      class="w-[14px] h-[14px] flex-none items-center justify-center"
    >
      {/* Keyed by kind so a change of state redraws the Canvas glyph. */}
      <Each of={[token().kind]} key={(kind) => kind}>
        {() => <Icon name={token().icon} size={12} color={token().colorToken} decorative />}
      </Each>
    </View>
  );
}
