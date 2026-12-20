import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Icon } from "./icons";
import { IconButton } from "./icon-button";

export type ToastProps = {
  readonly text: string;
  readonly onDismiss: () => void;
  readonly testID?: string;
  readonly actionLabel?: string;
  readonly onAction?: () => void;
  readonly actionTestID?: string;
};

/**
 * Bottom-centered status toast (design Storage cleaned, Resources profile).
 */
export function Toast(props: ToastProps) {
  const hasAction =
    props.actionLabel != null &&
    props.actionLabel !== "" &&
    props.onAction != null;
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.text}
      class="absolute left-1/2 bottom-6 -translate-x-1/2 z-50 flex-row items-center gap-2.5 px-3.5 py-2 rounded-[9px] bg-foreground shadow-lg"
    >
      <Icon name="check-circle" size={16} color="background" decorative />
      <Text class="text-[12.5px] leading-[16px] text-background">{props.text}</Text>
      <If when={hasAction}>
        <NshButton
          testID={props.actionTestID ?? "toast-action"}
          accessibilityLabel={props.actionLabel}
          onPress={() => props.onAction?.()}
          class="h-4 flex-row items-center justify-center px-1 hover:opacity-80 active:opacity-70 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
        >
          <Text class="text-[12.5px] leading-[16px] font-medium text-background">
            {props.actionLabel}
          </Text>
        </NshButton>
      </If>
      <If when={!hasAction}>
        <IconButton
          icon="x"
          size="sm"
          variant="ghost"
          testID={props.testID != null ? `${props.testID}-dismiss` : "toast-dismiss"}
          accessibilityLabel="Dismiss"
          onPress={props.onDismiss}
        />
      </If>
    </View>
  );
}
