import { Text, View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { AutonomySettings } from "../autonomy/autonomy-settings";
import { TaskDetail } from "../tasks/task-detail";
import { createReviewerFake, type ReviewerFake } from "./reviewer-fake-client";
import {
  REVIEWER_POLICY_OFF,
  REVIEWER_POLICY_ON,
  REVIEWER_POLICY_PICKED,
  REVIEWER_PROJECT,
  REVIEWER_TASK,
  REVIEW_CANCELLED,
  REVIEW_DONE,
  REVIEW_EARLIER,
  REVIEW_QUEUED,
  REVIEW_RUNNING,
} from "./reviewer-fixtures";
import { ReviewerBlock, ReviewerDecideNote } from "./reviewer-block";
import { ReviewerCard } from "./reviewer-card";
import type { ReviewerPolicyDto, TaskReviewRecordDto } from "../../generated";
import { signal } from "nsh";

export type ReviewerHarnessMode =
  | "card"
  | "card-error"
  | "card-saved"
  | "settings-suggested"
  | "settings-picked"
  | "block-queued"
  | "block-running"
  | "block-cancelled"
  | "block-done"
  | "block-hidden"
  | "review-done"
  | "review-running"
  | "reload";

/** Fake-daemon harness for the reviewer card, review block and screenshots. */
export function mountReviewerHarness(mode: ReviewerHarnessMode): void {
  function Harness() {
    const fake = createReviewerFake(optionsFor(mode));
    const showLog = mode !== "settings-suggested" && mode !== "settings-picked"
      && mode !== "review-done" && mode !== "review-running";
    return (
      <View class="flex-1 bg-background">
        <If when={showLog}>
          <Text testID="reviewer-harness-log" class="px-2 text-[11px] text-fg-3">
            {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
          </Text>
        </If>
        <If when={fake.ready()}>
          <HarnessBody mode={mode} fake={fake} />
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="reviewer-harness">
      <Harness />
    </Window>
  ));
}

function HarnessBody(props: {
  readonly mode: ReviewerHarnessMode;
  readonly fake: ReviewerFake;
}) {
  if (props.mode === "settings-suggested" || props.mode === "settings-picked") {
    return (
      <AutonomySettings client={props.fake.client} project={REVIEWER_PROJECT} />
    );
  }
  if (props.mode === "review-done" || props.mode === "review-running") {
    return (
      <TaskDetail
        task={REVIEWER_TASK}
        client={props.fake.client}
        onClose={() => undefined}
      />
    );
  }
  if (props.mode.startsWith("block") || props.mode === "reload") {
    return <BlockHost fake={props.fake} />;
  }
  return <ReviewerCard client={props.fake.client} project={REVIEWER_PROJECT} />;
}

function BlockHost(props: { readonly fake: ReviewerFake }) {
  const open = signal(false);
  return (
    <View class="p-4 gap-3">
      <ReviewerBlock
        client={props.fake.client}
        project={REVIEWER_PROJECT.id}
        task={REVIEWER_TASK.id}
        onOpenChange={(next) => open.set(next)}
      />
      <ReviewerDecideNote open={open()} />
      <If when={props.fake.commandLog().includes("reload-ready")}>
        <Text testID="reviewer-reload-flag">reload-ready</Text>
      </If>
    </View>
  );
}

function optionsFor(mode: ReviewerHarnessMode): {
  policy: ReviewerPolicyDto;
  reviews: readonly TaskReviewRecordDto[];
  saveError?: string;
  withSettings?: boolean;
  withReview?: boolean;
} {
  if (mode === "card-error") {
    return { policy: REVIEWER_POLICY_ON, reviews: [], saveError: "reviewer save failed" };
  }
  if (mode === "card-saved" || mode === "settings-picked") {
    return {
      policy: REVIEWER_POLICY_PICKED,
      reviews: [],
      withSettings: mode === "settings-picked",
    };
  }
  if (mode === "settings-suggested") {
    return { policy: REVIEWER_POLICY_ON, reviews: [], withSettings: true };
  }
  if (mode === "block-hidden") {
    return { policy: REVIEWER_POLICY_OFF, reviews: [] };
  }
  if (mode === "block-queued") {
    return { policy: REVIEWER_POLICY_ON, reviews: [REVIEW_QUEUED] };
  }
  if (mode === "block-running" || mode === "review-running") {
    return {
      policy: REVIEWER_POLICY_ON,
      reviews: [REVIEW_RUNNING],
      withReview: mode === "review-running",
    };
  }
  if (mode === "block-cancelled") {
    return { policy: REVIEWER_POLICY_ON, reviews: [REVIEW_CANCELLED] };
  }
  if (mode === "block-done" || mode === "review-done") {
    return {
      policy: REVIEWER_POLICY_ON,
      reviews: [REVIEW_EARLIER, REVIEW_DONE],
      withReview: mode === "review-done",
    };
  }
  if (mode === "reload") {
    return { policy: REVIEWER_POLICY_ON, reviews: [REVIEW_QUEUED] };
  }
  return { policy: REVIEWER_POLICY_ON, reviews: [] };
}
