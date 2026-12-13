import { Text, View, signal } from "nsh";
import { errorMessage } from "../../api";
import type { PermissionOption, PermissionRequest } from "../../generated";
import { Button } from "../../ui";
import {
  permissionOptionView,
  sortPermissionOptions,
} from "./option-label";

export type PermissionBarProps = {
  readonly request: PermissionRequest;
  /** Agent display name for the headline. */
  readonly agentName: string;
  /** 1-based index among this agent's pending requests. */
  readonly position: number;
  readonly total: number;
  readonly answering?: boolean;
  readonly error?: string | null;
  readonly onAnswer?: (optionId: string) => void | Promise<void>;
  readonly testID?: string;
};

/**
 * Bottom permission prompt: title, reason, options from the request, "N of M".
 */
export function PermissionBar(props: PermissionBarProps) {
  const localError = signal<string | null>(null);

  async function choose(optionId: string): Promise<void> {
    if (props.onAnswer == null || props.answering === true) {
      return;
    }
    localError.set(null);
    try {
      await props.onAnswer(optionId);
    } catch (err) {
      localError.set(errorMessage(err));
    }
  }

  const errorText = () => localError() ?? props.error ?? null;

  return (
    <View
      testID={props.testID ?? "permission-bar"}
      class="flex-row items-center gap-2.5 flex-wrap px-3 py-2.5 rounded-(--radius-panel) bg-s-wait-bg border border-s-wait max-w-[900px]"
    >
      <View class="flex-1 min-w-[200px] gap-0.5">
        <Text
          testID="permission-bar-title"
          class="text-[13px] leading-[18px] text-foreground"
        >
          {`${props.agentName} wants to run ${props.request.tool_title}`}
        </Text>
        <If when={props.request.description !== ""}>
          <Text
            testID="permission-bar-reason"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            {props.request.description}
          </Text>
        </If>
      </View>
      <Each
        of={sortPermissionOptions(props.request.options)}
        key={(o: PermissionOption) => o.id}
      >
        {(option) => {
          const view = () => permissionOptionView(option());
          return (
            <Button
              label={view().label}
              size="sm"
              variant={view().variant}
              testID={`permission-option-${view().id}`}
              disabled={props.answering === true}
              onPress={() => void choose(view().id)}
            />
          );
        }}
      </Each>
      <Text
        testID="permission-bar-position"
        class="text-[12px] leading-[16px] font-mono text-muted-foreground flex-none"
      >
        {`${props.position} of ${props.total}`}
      </Text>
      <If when={errorText() != null && errorText() !== ""}>
        <Text
          testID="permission-bar-error"
          class="w-full text-[12px] leading-[16px] text-destructive"
        >
          {errorText()}
        </Text>
      </If>
    </View>
  );
}
