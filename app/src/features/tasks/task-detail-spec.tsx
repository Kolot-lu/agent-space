import { Scroll, Text, View, type JSX } from "nsh";
import type { TaskSpec } from "../../generated";

export type TaskDetailSpecProps = {
  readonly spec: TaskSpec;
  /** Shown right under the description. */
  readonly afterDescription?: JSX.Element;
  /** Shown after the spec, in the same scroll. */
  readonly children?: JSX.Element;
};

/**
 * Spec tab: description plus optional steps, files, acceptance.
 */
export function TaskDetailSpec(props: TaskDetailSpecProps) {
  const hasSteps = props.spec.steps.length > 0;
  const hasFiles = props.spec.files.length > 0;
  const hasAcceptance = props.spec.acceptance.length > 0;
  return (
    <Scroll testID="task-detail-spec" class="flex-1 min-h-0" contentClass="gap-3.5">
      <Text class="text-[13px] leading-[18px] text-foreground">
        {props.spec.description}
      </Text>
      {props.afterDescription}
      <If when={hasSteps}>
        <View class="gap-1.5">
          <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
            Steps
          </Text>
          <View class="gap-1 pl-1">
            <Each of={numbered(props.spec.steps)} key={(s) => s}>
              {(step) => (
                <Text class="text-[13px] leading-[18px] text-foreground">
                  {step()}
                </Text>
              )}
            </Each>
          </View>
        </View>
      </If>
      <If when={hasFiles}>
        <View class="gap-1.5">
          <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
            Files
          </Text>
          <View class="gap-1">
            <Each of={props.spec.files} key={(f) => f}>
              {(file) => (
                <Text class="font-mono text-[12px] leading-[17px] text-foreground">
                  {file()}
                </Text>
              )}
            </Each>
          </View>
        </View>
      </If>
      <If when={hasAcceptance}>
        <View class="gap-1.5">
          <Text class="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
            Acceptance
          </Text>
          <View class="gap-1.5">
            <Each of={props.spec.acceptance} key={(a) => a}>
              {(item) => (
                <Text class="text-[13px] leading-[18px] text-foreground">
                  {item()}
                </Text>
              )}
            </Each>
          </View>
        </View>
      </If>
      {props.children}
    </Scroll>
  );
}

function numbered(steps: readonly string[]): string[] {
  return steps.map((step, index) => `${index + 1}. ${step}`);
}
