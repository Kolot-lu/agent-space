import { View, effect } from "nsh";
import type { DaemonClient } from "../api";
import {
  ChangesetReviewScreen,
  closeChangesetReview,
  reviewChangesetId,
} from "../features/changesets";
import type { Project } from "../generated";

/**
 * Full-pane review overlay for the open project's current changeset.
 */
export function ChangesetReviewHost(props: {
  readonly project: Project;
  readonly client: DaemonClient;
}) {
  let seen = props.project.id;
  effect(() => {
    const id = props.project.id;
    if (id !== seen) {
      seen = id;
      closeChangesetReview();
    }
  });
  return (
    <View class="flex-1 min-w-0">
      <ChangesetReviewScreen
        client={props.client}
        project={props.project.id}
        changeset={reviewChangesetId()!}
        onClose={() => closeChangesetReview()}
      />
    </View>
  );
}
