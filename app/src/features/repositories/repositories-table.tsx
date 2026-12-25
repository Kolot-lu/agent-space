import { Text, View } from "nsh";
import { Button, Chip, StatusPill } from "../../ui";
import { displayHomePath } from "../../ui";
import { repoStatusKind, repoStatusLabel } from "./repo-status";
import type { RepositoriesController } from "./repositories-controller";

/** Repository table: name, path, branch, remote, roles. */
export function RepositoriesTable(props: {
  readonly controller: RepositoriesController;
}) {
  const controller = props.controller;
  return (
    <View
      testID="repositories-table"
      class="bg-card border border-border rounded-(--radius-panel) overflow-hidden"
    >
      <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
        <Header class="w-[13%] flex-none" label="Name" />
        <Header class="w-[13%] flex-none" label="Path" />
        <Header class="w-[17%] flex-none" label="Default branch" />
        <Header class="flex-1 min-w-[80px]" label="Remote" />
        <Header class="w-[18%] flex-none" label="Roles using it" />
        <View class="w-[140px] flex-none" />
      </View>
      <Each of={controller.repos()} key={(repo) => repo.id}>
        {(repo) => (
          <RepoRow repo={repo()} controller={controller} />
        )}
      </Each>
    </View>
  );
}

function Header(props: { readonly label: string; readonly class: string }) {
  return (
    <Text
      class={`${props.class} text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground`}
    >
      {props.label}
    </Text>
  );
}

function RepoRow(props: {
  readonly repo: ReturnType<RepositoriesController["repos"]>[number];
  readonly controller: RepositoriesController;
}) {
  const repo = props.repo;
  const status = () => props.controller.statuses()[repo.id];
  return (
    <View
      testID={`repositories-row-${repo.name}`}
      class="flex-row items-start px-3.5 py-2 border-b border-border gap-2"
    >
      <View class="w-[13%] flex-none flex-row flex-wrap items-center gap-1 min-w-0">
        <Chip label={repo.name} icon="branch" />
        <If when={repo.primary === true}>
          <Chip label="primary" testID={`repositories-primary-${repo.name}`} />
        </If>
      </View>
      <Text class="w-[13%] flex-none font-mono text-[12px] text-foreground truncate">
        {displayHomePath(repo.path)}
      </Text>
      <View class="w-[17%] flex-none flex-row items-center gap-1 min-w-0 overflow-hidden">
        <Text class="shrink min-w-0 font-mono text-[12px] text-foreground truncate" style={{ numberOfLines: 1 }}>
          {repo.default_branch}
        </Text>
        <StatusPill
          kind={repoStatusKind(status())}
          label={repoStatusLabel(status())}
          testID={`repositories-status-${repo.name}`}
        />
      </View>
      <Text class="flex-1 min-w-[80px] font-mono text-[12px] text-muted-foreground truncate">
        {repo.remote ?? "—"}
      </Text>
      <View class="w-[18%] flex-none flex-row flex-wrap gap-1">
        <Each of={props.repo.roles ?? []} key={(role) => role}>
          {(role) => <Chip label={role()} />}
        </Each>
        <Each of={props.repo.readers ?? []} key={(role) => role}>
          {(role) => (
            <Chip
              label={role()}
              icon="eye"
              testID={`repositories-reader-${repo.name}-${role()}`}
            />
          )}
        </Each>
      </View>
      <View class="w-[140px] flex-none flex-row justify-end gap-1">
        <If when={repo.primary !== true}>
          <Button
            label="Primary"
            size="sm"
            variant="ghost"
            testID={`repositories-make-primary-${repo.name}`}
            accessibilityLabel={`Make ${repo.name} primary`}
            onPress={() => {
              void props.controller.makePrimary(repo.id);
            }}
          />
        </If>
        <Button
          label="Remove"
          size="sm"
          variant="ghost"
          testID={`repositories-remove-${repo.name}`}
          accessibilityLabel={`Remove ${repo.name}`}
          onPress={() => props.controller.askRemove(repo.id)}
        />
      </View>
    </View>
  );
}
