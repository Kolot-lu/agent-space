import { Scroll, Text, View, type JSX } from "nsh";
import type { DaemonClient } from "../../api";
import type { ChangesetId, ProjectId } from "../../generated";
import { Button, LoadingIndicator, TextInput } from "../../ui";
import { pendingItemCount } from "./change-item-map";
import { createReviewController } from "./changeset-review-controller";
import { ChangesetGroups } from "./changeset-groups";
import type { ChangeItemAction } from "./change-item-map";

export type ChangesetReviewScreenProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly changeset: ChangesetId;
  readonly onClose?: () => void;
  /** Heading above the reason; defaults to "Review changes". */
  readonly title?: string;
  /** Shown above the review inside the same scroll (e.g. onboarding findings). */
  readonly header?: JSX.Element;
};

/**
 * Review one changeset: grouped items, per-item actions, approve all sensitive.
 */
export function ChangesetReviewScreen(props: ChangesetReviewScreenProps) {
  const review = createReviewController({
    client: () => props.client,
    project: () => props.project,
    changeset: () => props.changeset,
  });
  const pending = () => pendingItemCount(review.sheet()?.items ?? []);
  const applied = () =>
    (review.sheet()?.items ?? []).filter((item) => item.status === "applied")
      .length;

  function onAction(action: ChangeItemAction, index: number): void {
    if (action === "approve") {
      void review.approve(index);
      return;
    }
    if (action === "reject") {
      void review.reject(index);
      return;
    }
    if (action === "undo") {
      void review.undo(index);
      return;
    }
    void review.retry(index);
  }

  return (
    <View testID="changeset-review-root" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <View class="w-full max-w-[860px] gap-3">
          {props.header}
          <View class="flex-row flex-wrap items-start gap-3">
            <View class="flex-1 min-w-[240px] gap-1">
              <Text
                testID="changeset-review-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                {props.title ?? "Review changes"}
              </Text>
              <Text
                testID="changeset-review-reason"
                class="text-[13px] leading-[18px] text-muted-foreground"
              >
                {review.sheet()?.reason ?? "Loading proposal…"}
              </Text>
            </View>
            <View class="flex-row flex-none items-center gap-2">
              <Button
                label="Ask coordinator to change…"
                icon="message"
                size="sm"
                testID="changeset-review-ask"
                onPress={() => review.openAsk()}
              />
              <Button
                label={`Approve all sensitive (${pending()})`}
                icon="shield"
                variant="primary"
                disabled={pending() === 0 || review.acting()}
                testID="changeset-review-approve-all"
                onPress={() => void review.approve()}
              />
              <If when={props.onClose != null}>
                <Button
                  label="Close"
                  icon="x"
                  size="sm"
                  testID="changeset-review-close"
                  onPress={() => props.onClose?.()}
                />
              </If>
            </View>
          </View>
          <View class="flex-row flex-wrap gap-1.5">
            <Text class="text-[12px] text-muted-foreground">
              {`${applied()} applied`}
            </Text>
            <Text class="text-[12px] text-s-wait">
              {pending() === 1
                ? "1 needs approval"
                : `${pending()} need approval`}
            </Text>
          </View>
          <If when={review.askOpen()}>
            <View class="flex-row items-center gap-2">
              <TextInput
                testID="changeset-review-ask-input"
                accessibilityLabel="Ask coordinator to change"
                value={review.askDraft()}
                onChange={(value) => review.askDraft.set(value)}
                class="flex-1"
              />
              <Button
                label="Send"
                variant="primary"
                size="sm"
                testID="changeset-review-ask-send"
                disabled={review.acting()}
                onPress={() => void review.sendAsk()}
              />
            </View>
          </If>
          <If when={review.loading() && review.sheet() == null}>
            <LoadingIndicator
              testID="changeset-review-loading"
              label="Loading changes"
            />
          </If>
          <If when={review.error() != null && review.error() !== ""}>
            <Text
              testID="changeset-review-error"
              class="text-[13px] text-destructive"
            >
              {review.error()}
            </Text>
          </If>
          <If when={review.sheet()}>
            {(sheet) => (
              <ChangesetGroups
                items={sheet().items}
                why={sheet().reason}
                acting={review.acting()}
                onAction={onAction}
              />
            )}
          </If>
        </View>
      </Scroll>
    </View>
  );
}
