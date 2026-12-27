import { Text, View } from "nsh";
import type { Agent, RepoCheckout } from "../../generated";
import { Icon, displayProjectPath } from "../../ui";

/** Read-only snapshots of an agent; none for in-place agents or older payloads. */
export function readOnlyCheckouts(agent: Agent): readonly RepoCheckout[] {
  const workspace = agent.workspace;
  return workspace?.kind === "worktree" || workspace?.kind === "read_only"
    ? (workspace.read_only ?? [])
    : [];
}

/** Snapshot folders end in `.ro`; the rest is the repo's directory name. */
function snapshotName(checkout: RepoCheckout): string {
  const base = checkout.path.split("/").filter((part) => part !== "").pop() ?? checkout.repo;
  return base.endsWith(".ro") ? base.slice(0, -3) : base;
}

/** One line per snapshot: eye, repo name, "read-only", then its folder. */
export function ReadOnlyCheckouts(props: {
  readonly checkouts: readonly RepoCheckout[];
  readonly remoteDevice?: string;
}) {
  return (
    <View testID="agent-read-only" class="gap-1.5">
      <Each of={[...props.checkouts]} key={(checkout: RepoCheckout) => checkout.repo}>
        {(checkout) => (
          <View
            testID={`agent-read-only-${snapshotName(checkout())}`}
            class="gap-0.5"
          >
            <View class="flex-row items-center gap-1.5">
              <Icon name="eye" size={14} color="fg-3" decorative />
              <Text class="font-mono text-[11.5px] text-foreground">
                {snapshotName(checkout())}
              </Text>
              <Text class="text-[12px] text-fg-3">read-only</Text>
            </View>
            <Text class="pl-5 font-mono text-[11px] leading-[16px] text-fg-3">
              {displayProjectPath(checkout().path, props.remoteDevice)}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}
