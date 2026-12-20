import { Text, View } from "nsh";
import { Icon } from "./icons";
import { IconButton } from "./icon-button";

export type ToastProps = {
  readonly text: string;
  readonly onDismiss: () => void;
  readonly testID?: string;
};

/**
 * Bottom-centered status toast (design Storage cleaned).
 */
export function Toast(props: ToastProps) {
  return (
    <View
      testID={props.testID}
      accessibilityLabel={props.text}
      class="absolute left-1/2 bottom-6 -translate-x-1/2 z-50 flex-row items-center gap-2.5 px-3.5 py-2 rounded-[9px] bg-foreground shadow-lg"
    >
      <Icon name="check-circle" size={16} color="background" decorative />
      <Text class="text-[12.5px] leading-[16px] text-background">{props.text}</Text>
      <IconButton
        icon="x"
        size="sm"
        variant="ghost"
        testID={props.testID != null ? `${props.testID}-dismiss` : "toast-dismiss"}
        accessibilityLabel="Dismiss"
        onPress={props.onDismiss}
      />
    </View>
  );
}
