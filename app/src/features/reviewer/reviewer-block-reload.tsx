import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { Text, View, signal } from "nsh";
import { Button } from "../../ui";
import { ReviewerBlock, ReviewerDecideNote } from "./reviewer-block";
import { createReviewerFake } from "./reviewer-fake-client";
import {
  REVIEWER_POLICY_ON,
  REVIEWER_PROJECT,
  REVIEWER_TASK,
  REVIEW_DONE,
  REVIEW_QUEUED,
} from "./reviewer-fixtures";

function Harness() {
  const fake = createReviewerFake({
    policy: REVIEWER_POLICY_ON,
    reviews: [REVIEW_QUEUED],
  });
  const open = signal(false);
  return (
    <View class="flex-1 bg-background p-4 gap-3">
      <Text testID="reviewer-harness-log" class="text-[11px] text-fg-3">
        {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
      </Text>
      <Button
        testID="reviewer-harness-emit-other"
        label="Other task"
        size="sm"
        onPress={() => {
          fake.setReviews([REVIEW_DONE]);
          fake.emit({
            type: "task_review_changed",
            project: REVIEWER_PROJECT.id,
            task: "11111111-1111-4111-8111-111111111302",
          });
        }}
      />
      <Button
        testID="reviewer-harness-emit-this"
        label="This task"
        size="sm"
        onPress={() => {
          fake.setReviews([REVIEW_DONE]);
          fake.emit({
            type: "task_review_changed",
            project: REVIEWER_PROJECT.id,
            task: REVIEWER_TASK.id,
          });
        }}
      />
      <If when={fake.ready()}>
        <ReviewerBlock
          client={fake.client}
          project={REVIEWER_PROJECT.id}
          task={REVIEWER_TASK.id}
          onOpenChange={(next) => open.set(next)}
        />
        <ReviewerDecideNote open={open()} />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="reviewer-reload-harness">
    <Harness />
  </Window>
));
