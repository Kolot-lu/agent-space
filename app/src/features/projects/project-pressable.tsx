import type { JSX } from "nsh";
import { View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { Project } from "../../generated";

export type ProjectPressableProps = {
  readonly testID: string;
  readonly project: Project;
  readonly onOpen?: (project: Project) => void;
  readonly class?: string;
  readonly children: JSX.Element;
};

/**
 * Pressable project row/card; plain View when `onOpen` is omitted.
 */
export function ProjectPressable(props: ProjectPressableProps) {
  if (props.onOpen == null) {
    return (
      <View testID={props.testID} class={props.class}>
        {props.children}
      </View>
    );
  }
  return (
    <NshButton
      testID={props.testID}
      onPress={() => props.onOpen?.(props.project)}
      class={props.class}
    >
      {props.children}
    </NshButton>
  );
}
