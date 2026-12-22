import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import {
  AppDialog,
  Button,
  Chip,
  EmptyState,
  LoadingIndicator,
} from "../../ui";
import {
  createRepositoriesController,
  type PickRepoFolder,
} from "./repositories-controller";
import { RepositoriesChecks } from "./repositories-checks";
import { RepositoriesMatrix } from "./repositories-matrix";
import { RepositoriesTable } from "./repositories-table";

export type RepositoriesScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly pickFolder?: PickRepoFolder;
};

/** Project settings → Repositories. */
export function RepositoriesScreen(props: RepositoriesScreenProps) {
  const controller = createRepositoriesController(
    props.client,
    props.project,
    props.pickFolder,
  );
  const removeName = () => {
    const id = controller.removeId();
    return controller.repos().find((repo) => repo.id === id)?.name ?? "";
  };
  return (
    <View testID="repositories-screen" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[1000px] gap-4">
          <View class="flex-row items-start gap-3">
            <View class="flex-1 gap-1">
              <Text
                testID="repositories-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Repositories
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                {`Git repositories in ${props.project.name}. Agents get a worktree in each repo their role writes to.`}
              </Text>
            </View>
            <Button
              label="Add repository"
              icon="plus"
              testID="repositories-add"
              onPress={() => {
                void controller.add();
              }}
            />
          </View>
          <If when={controller.loading()}>
            <LoadingIndicator label="Loading repositories" />
          </If>
          <If when={controller.error()}>
            {(message) => (
              <EmptyState
                title="Could not load repositories"
                description={message()}
                testID="repositories-error"
              />
            )}
          </If>
          <If when={!controller.loading() && controller.error() == null}>
            <If when={controller.repos().length === 0}>
              <EmptyState
                title="No repositories"
                description="Add a git folder so agents can check it out."
                testID="repositories-empty"
              />
            </If>
            <If when={controller.repos().length > 0}>
              <RepositoriesTable controller={controller} />
              <RepositoriesMatrix controller={controller} />
              <RepositoriesChecks controller={controller} />
              <ShownElsewhere repos={controller.repos().map((repo) => repo.name)} />
            </If>
          </If>
          <If when={controller.actionError()}>
            {(message) => (
              <Text
                testID="repositories-action-error"
                class="text-[13px] text-destructive"
              >
                {message()}
              </Text>
            )}
          </If>
        </View>
      </Scroll>
      <AppDialog
        open={controller.removeId() != null}
        role="alertdialog"
        accessibilityLabel="Remove repository"
        onOpenChange={(event) => {
          if (!event.open) {
            controller.cancelRemove();
          }
        }}
        class="m-auto w-[420px] gap-3 rounded-(--radius-panel) bg-card p-5"
      >
        <View testID="repositories-remove-dialog" class="gap-3">
          <Text class="text-[16px] font-semibold text-foreground">
            {`Remove ${removeName()}?`}
          </Text>
          <Text class="text-[13px] text-muted-foreground">
            Files on disk stay in place. Removal is blocked while agents have a
            checkout there.
          </Text>
          <View class="flex-row justify-end gap-2">
            <Button
              label="Cancel"
              testID="repositories-remove-cancel"
              onPress={controller.cancelRemove}
            />
            <Button
              label="Remove"
              variant="danger"
              testID="repositories-remove-confirm"
              onPress={() => {
                void controller.confirmRemove();
              }}
            />
          </View>
        </View>
      </AppDialog>
    </View>
  );
}

function ShownElsewhere(props: { readonly repos: readonly string[] }) {
  const first = () => props.repos[0] ?? "backend";
  return (
    <View
      testID="repositories-shown-elsewhere"
      class="bg-card border border-border rounded-(--radius-panel) px-3.5 py-3 gap-2"
    >
      <Text class="text-[14px] font-semibold text-foreground">Shown elsewhere as</Text>
      <View class="flex-row flex-wrap items-center gap-3">
        <Text class="text-[12px] text-muted-foreground">Task card</Text>
        <Chip label={first()} icon="branch" />
        <Text class="text-[12px] text-muted-foreground">Plan node</Text>
        <Chip label={first()} icon="branch" />
        <Text class="text-[12px] text-muted-foreground">Command row</Text>
        <Chip label={first()} icon="branch" />
      </View>
      <Text class="text-[12px] text-muted-foreground">
        A task that touches two repos shows two chips and gets one branch per
        repo with the same name.
      </Text>
    </View>
  );
}
