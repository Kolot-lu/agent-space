import { Text, View, effect, signal } from "nsh";
import { prModeNote } from "../../api";
import type { ProjectRepo } from "../../generated";
import { Button, TextInput } from "../../ui";
import {
  draftsFromRepo,
  type MergeCheckDraft,
  validateMergeChecks,
} from "./merge-checks";
import type { RepositoriesController } from "./repositories-controller";

/** Per-repo merge checks: list, add, edit, remove, reorder and save. */
export function RepositoriesChecks(props: {
  readonly controller: RepositoriesController;
}) {
  return (
    <View testID="repositories-checks" class="gap-3">
      <View class="gap-1">
        <Text class="text-[14px] font-semibold text-foreground">Merge checks</Text>
        <Text class="text-[12px] text-muted-foreground">
          A repository with checks merges through the queue. Checks run on the
          merge candidate before the target branch moves.
        </Text>
      </View>
      <Each of={props.controller.repos()} key={(repo) => repo.id}>
        {(repo) => (
          <RepoChecksCard repo={repo()} controller={props.controller} />
        )}
      </Each>
    </View>
  );
}

function RepoChecksCard(props: {
  readonly repo: ProjectRepo;
  readonly controller: RepositoriesController;
}) {
  const drafts = signal<MergeCheckDraft[]>(draftsFromRepo(props.repo));
  const error = signal<string | null>(null);
  effect(() => {
    drafts.set(draftsFromRepo(props.repo));
  });
  return (
    <View
      testID={`repositories-checks-${props.repo.name}`}
      class="bg-card border border-border rounded-(--radius-panel) px-3.5 py-3 gap-2"
    >
      <Text class="text-[13px] font-semibold text-foreground">
        {props.repo.name}
      </Text>
      <If when={props.controller.prMode().get(props.repo.id)}>
        {(host) => (
          <Text
            testID={`repositories-pr-mode-${props.repo.name}`}
            class="text-[12px] text-muted-foreground"
          >
            {`${prModeNote(host())}. Approve opens a pull request instead of merging here.`}
          </Text>
        )}
      </If>
      <Each of={drafts()} key="index">
        {(row, index) => (
          <CheckRow
            repoName={props.repo.name}
            index={index()}
            draft={row()}
            last={index() === drafts().length - 1}
            onChange={(next) =>
              drafts.set(
                drafts().map((item, at) => (at === index() ? next : item)),
              )
            }
            onMove={(delta) => drafts.set(moveDraft(drafts(), index(), delta))}
            onRemove={() =>
              drafts.set(drafts().filter((_, at) => at !== index()))
            }
          />
        )}
      </Each>
      <If when={error()}>
        {(message) => (
          <Text
            testID={`repositories-checks-error-${props.repo.name}`}
            class="text-[12px] text-destructive"
          >
            {message()}
          </Text>
        )}
      </If>
      <View class="flex-row justify-end gap-2">
        <Button
          label="Add check"
          size="sm"
          testID={`repositories-checks-add-${props.repo.name}`}
          onPress={() => drafts.set([...drafts(), { name: "", argv: "" }])}
        />
        <Button
          label="Save checks"
          size="sm"
          variant="primary"
          testID={`repositories-checks-save-${props.repo.name}`}
          onPress={() => {
            const problem = validateMergeChecks(drafts());
            error.set(problem);
            if (problem != null) {
              return;
            }
            void props.controller.saveChecks(props.repo.id, drafts());
          }}
        />
      </View>
    </View>
  );
}

function CheckRow(props: {
  readonly repoName: string;
  readonly index: number;
  readonly draft: MergeCheckDraft;
  readonly last: boolean;
  readonly onChange: (next: MergeCheckDraft) => void;
  readonly onMove: (delta: number) => void;
  readonly onRemove: () => void;
}) {
  return (
    <View class="flex-row items-center gap-2">
      <View class="w-[140px]">
        <TextInput
          value={props.draft.name}
          placeholder="fmt"
          accessibilityLabel={`Check name ${props.index + 1} for ${props.repoName}`}
          testID={`repositories-check-name-${props.repoName}-${props.index}`}
          onChange={(name) => props.onChange({ ...props.draft, name })}
        />
      </View>
      <View class="flex-1">
        <TextInput
          value={props.draft.argv}
          placeholder="cargo fmt --all"
          accessibilityLabel={`Check command ${props.index + 1} for ${props.repoName}`}
          testID={`repositories-check-argv-${props.repoName}-${props.index}`}
          onChange={(argv) => props.onChange({ ...props.draft, argv })}
        />
      </View>
      <Button
        label="Up"
        size="sm"
        variant="ghost"
        disabled={props.index === 0}
        testID={`repositories-check-up-${props.repoName}-${props.index}`}
        onPress={() => props.onMove(-1)}
      />
      <Button
        label="Down"
        size="sm"
        variant="ghost"
        disabled={props.last}
        testID={`repositories-check-down-${props.repoName}-${props.index}`}
        onPress={() => props.onMove(1)}
      />
      <Button
        label="Remove"
        size="sm"
        variant="ghost"
        testID={`repositories-check-remove-${props.repoName}-${props.index}`}
        onPress={props.onRemove}
      />
    </View>
  );
}

function moveDraft(
  rows: readonly MergeCheckDraft[],
  index: number,
  delta: number,
): MergeCheckDraft[] {
  const next = [...rows];
  const target = index + delta;
  const current = next[index];
  const swap = next[target];
  if (current == null || swap == null) {
    return next;
  }
  next[index] = swap;
  next[target] = current;
  return next;
}
