import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { TaskId } from "../../generated";
import { Icon, Panel, ProgressBar } from "../../ui";
import type { NowSummary } from "./plan-current";
import { planPhaseLabel } from "./plan-phase-list";

export type PlanNowProps = {
  /** `null` when no phase has open tasks. */
  readonly now: NowSummary | null;
  /** What to say then. */
  readonly idle: string;
  /** Permissions and questions of this project that wait for the user. */
  readonly waiting: number;
  readonly onShowWaiting?: () => void;
  readonly onOpenTask: (task: TaskId) => void;
};

const LINE =
  "self-start flex-row items-center gap-1.5 rounded-(--radius-sm) px-1 -mx-1 text-left hover:bg-surface-2 active:bg-surface-3 focus-visible:outline-2 focus-visible:outline-ring";

function counts(now: NowSummary): string {
  return [
    `${now.left} ${now.left === 1 ? "task" : "tasks"} left`,
    now.inProgress > 0 ? `${now.inProgress} in progress` : "",
    now.inReview > 0 ? `${now.inReview} in review` : "",
    now.workers.length > 0 ? now.workers.join(", ") : "",
  ]
    .filter((part) => part !== "")
    .join(" · ");
}

/** Where the project is now and what comes next. */
export function PlanNow(props: PlanNowProps) {
  const percent = () => Math.round(props.now?.phase.progress.percent ?? 0);
  return (
    <Panel testID="plan-now" class="px-3.5 py-3 gap-1.5">
      <If when={props.now != null}>
        <View class="flex-row items-center gap-3 flex-wrap">
          <Text testID="plan-now-phase" class="text-[15px] leading-[20px] font-semibold text-foreground">
            {`Now: ${props.now == null ? "" : planPhaseLabel(props.now.phase)}`}
          </Text>
          <View class="w-[180px]">
            <ProgressBar value={percent()} accessibilityLabel={`${percent()} percent done`} />
          </View>
          <Text testID="plan-now-percent" class="text-[12px] text-foreground tabular-nums">
            {`${percent()}%`}
          </Text>
        </View>
        <Text testID="plan-now-counts" class="text-[13px] leading-[18px] text-muted-foreground tabular-nums">
          {props.now == null ? "" : counts(props.now)}
        </Text>
        <If when={props.now?.next != null}>
          <NshButton
            testID="plan-now-next"
            accessibilityLabel={`Next: ${props.now?.next?.title ?? ""}`}
            onPress={() => props.onOpenTask(props.now!.next!.id)}
            class={LINE}
          >
            <Text class="text-[13px] leading-[18px] text-foreground">
              {`Next: ${props.now?.next?.title ?? ""}`}
            </Text>
          </NshButton>
        </If>
      </If>
      <If when={props.now == null}>
        <Text testID="plan-now-idle" class="text-[13px] leading-[18px] text-foreground">
          {props.idle}
        </Text>
      </If>
      <If when={props.waiting > 0}>
        <NshButton
          testID="plan-now-waiting"
          onPress={() => props.onShowWaiting?.()}
          class={LINE}
        >
          <Icon name="hourglass" size={12} color="s-wait" decorative />
          <Text class="text-[13px] leading-[18px] text-foreground">
            {`${props.waiting} ${props.waiting === 1 ? "item waits" : "items wait"} for you`}
          </Text>
        </NshButton>
      </If>
    </Panel>
  );
}
