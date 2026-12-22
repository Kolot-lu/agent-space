import { Text, View, openUrl, signal } from "nsh";
import { errorMessage, syncForgeNow, type DaemonClient } from "../../api";
import type { ForgeLinkDto, ProjectId, TaskId } from "../../generated";
import { Banner, Button, Chip } from "../../ui";
import { bindForgeLinks, openThreads, prChipOf, pullRequestsOf } from "./forge-links";

export type ReviewPullRequestProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly task: TaskId;
};

/**
 * Review tab: the pull requests KAS opened for this task, with CI, open review
 * threads, the reason KAS cannot continue and a manual sync.
 */
export function ReviewPullRequest(props: ReviewPullRequestProps) {
  const links = bindForgeLinks({
    client: () => props.client,
    project: () => props.project,
  });
  const busy = signal(false);
  const error = signal<string | null>(null);
  const mine = () => pullRequestsOf(links(), props.task);
  const sync = async (): Promise<void> => {
    busy.set(true);
    try {
      await syncForgeNow(props.client, props.project);
      error.set(null);
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  };
  return (
    <If when={mine().length > 0}>
      <View testID="review-pull-request" class="gap-2">
        <Each of={mine()} key={(link: ForgeLinkDto) => link.id}>
          {(link) => (
            <PullRequestRow
              link={link()}
              threads={openThreads(links(), link())}
              busy={busy()}
              onSync={() => void sync()}
            />
          )}
        </Each>
        <If when={error() != null}>
          <Text testID="review-pull-request-error" class="text-[13px] text-destructive">
            {error()}
          </Text>
        </If>
      </View>
    </If>
  );
}

function PullRequestRow(props: {
  readonly link: ForgeLinkDto;
  readonly threads: number;
  readonly busy: boolean;
  readonly onSync: () => void;
}) {
  const chip = () => prChipOf(props.link);
  const blocked = () => props.link.blocked ?? null;
  return (
    <View
      testID={`review-pr-${props.link.number}`}
      class="gap-2 rounded-(--radius) border border-border bg-card p-3"
    >
      <View class="flex-row flex-wrap items-center gap-2">
        <Chip
          testID={`review-pr-${props.link.number}-chip`}
          label={chip().label}
          icon="branch"
          tone={chip().tone}
          accessibilityLabel={chip().accessibilityLabel}
        />
        <If when={props.threads > 0}>
          <Text
            testID={`review-pr-${props.link.number}-threads`}
            class="text-[12px] text-muted-foreground"
          >
            {threadsText(props.threads)}
          </Text>
        </If>
        <View class="flex-1" />
        <Button
          testID={`review-pr-${props.link.number}-open`}
          label="Open on host"
          size="sm"
          variant="ghost"
          icon="external"
          onPress={() => void openUrl(props.link.url).catch(() => undefined)}
        />
        <Button
          testID="review-pr-sync"
          label="Sync now"
          size="sm"
          disabled={props.busy}
          onPress={props.onSync}
        />
      </View>
      <If when={blocked() != null}>
        <Banner tone="warn" testID={`review-pr-${props.link.number}-blocked`}>
          <Text class="text-[13px] leading-[18px] text-foreground">
            {`Blocked: ${blocked()}`}
          </Text>
        </Banner>
      </If>
    </View>
  );
}

/** "1 open review thread" / "3 open review threads". */
export function threadsText(count: number): string {
  return `${count} open review thread${count === 1 ? "" : "s"}`;
}
