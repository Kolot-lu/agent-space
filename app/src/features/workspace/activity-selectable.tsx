import type { JSX } from "nsh";
import { View } from "nsh";
import type { ViewRef } from "nsh";
import { popupActivityContextMenu } from "./activity-copy";

export type ActivitySelectableProps = {
  /** Whole message body for "Copy message". */
  readonly messageText: () => string;
  readonly testID?: string;
  readonly class?: string;
  readonly children: JSX.Element;
};

/**
 * Selectable row chrome with a shared right-click menu (Copy, Copy message,
 * Select all). Used for every activity text kind that is not a TextView.
 */
export function ActivitySelectable(props: ActivitySelectableProps) {
  let root: ViewRef | undefined;
  return (
    <View
      ref={(ref: ViewRef) => {
        root = ref;
      }}
      testID={props.testID}
      selectable
      class={["min-w-0", props.class ?? ""].join(" ")}
      onContextMenu={(event) => {
        popupActivityContextMenu({
          pagePosition: event.pagePosition,
          messageText: props.messageText(),
          onSelectAll: () => {
            root?.selectAll();
          },
        });
      }}
    >
      {props.children}
    </View>
  );
}
