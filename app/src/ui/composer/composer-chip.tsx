import { Text, View, type JSX } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon, type IconName } from "../icons";
import { textTooltip } from "../text-tooltip";

export type ComposerChipProps = {
  readonly testID?: string;
  readonly label: string;
  /** Dimmed text after the label (the model after the provider). */
  readonly detail?: string;
  readonly icon?: IconName;
  /** Replaces the icon (a provider logo). */
  readonly leading?: JSX.Element;
  readonly accessibilityLabel: string;
  readonly tooltip?: string;
  /** Renders a button (a popup trigger) with a chevron instead of a plain label. */
  readonly interactive?: boolean;
  readonly expanded?: boolean;
  readonly disabled?: boolean;
  readonly busy?: boolean;
  readonly danger?: boolean;
  readonly onPress?: () => void;
};

const CHIP =
  "h-(--control-h-sm) flex-none flex-row items-center gap-1.5 px-2 rounded-(--radius-sm)";

/**
 * Small pill in the composer toolbar: provider·model, effort, permission mode.
 * Plain by default; `interactive` makes it the trigger of a popup.
 */
export function ComposerChip(props: ComposerChipProps) {
  const body = (
    <>
      <If when={props.leading != null} else={<ChipIcon icon={props.icon} danger={props.danger} />}>
        {props.leading}
      </If>
      <Text
        class={`min-w-0 truncate text-[12px] leading-[16px] ${
          props.danger === true ? "text-destructive" : "text-fg-2"
        }`}
      >
        <Text class={props.danger === true ? "font-medium" : "font-medium text-foreground"}>
          {props.label}
        </Text>
        {props.detail != null && props.detail !== "" ? ` · ${props.detail}` : ""}
      </Text>
      <If when={props.interactive === true}>
        <Icon name="chev-down" size={12} color="fg-3" decorative />
      </If>
    </>
  );
  return (
    <If
      when={props.interactive === true}
      else={
        <View
          testID={props.testID}
          accessible
          accessibilityLabel={props.accessibilityLabel}
          tooltip={textTooltip(props.tooltip)}
          class={CHIP}
        >
          {body}
        </View>
      }
    >
      <NshButton
        testID={props.testID}
        accessibilityLabel={props.accessibilityLabel}
        tooltip={textTooltip(props.tooltip)}
        disabled={props.disabled}
        busy={props.busy}
        selected={props.expanded}
        onPress={props.onPress}
        class={`${CHIP} hover:bg-surface-3 selected:bg-surface-3`}
      >
        {body}
      </NshButton>
    </If>
  );
}

function ChipIcon(props: { readonly icon?: IconName; readonly danger?: boolean }) {
  return (
    <If when={props.icon != null}>
      <Icon
        name={props.icon as IconName}
        size={12}
        color={props.danger === true ? "destructive" : "fg-2"}
        decorative
      />
    </If>
  );
}
