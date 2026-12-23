import { Text, View } from "nsh";
import { Chip } from "../../ui";
import { ACCESS_ICON, ACCESS_LABEL, accessOf } from "./repo-access";
import type { RepoAccess } from "../../generated";
import type { RepositoriesController } from "./repositories-controller";

/** Role ↔ repository matrix: each cell cycles Write → Read → None. */
export function RepositoriesMatrix(props: {
  readonly controller: RepositoriesController;
}) {
  const controller = props.controller;
  return (
    <View testID="repositories-matrix" class="gap-2">
      <View class="flex-row items-baseline gap-2">
        <Text class="flex-1 text-[14px] font-semibold text-foreground">
          Roles ↔ repositories
        </Text>
        <Text class="text-[12px] text-muted-foreground">
          Click a cell to switch Write · Read · None
        </Text>
      </View>
      <View class="bg-card border border-border rounded-(--radius-panel) overflow-hidden">
        <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
          <Text class="w-[25%] flex-none text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
            Role
          </Text>
          <Each of={controller.repos()} key={(repo) => repo.id}>
            {(repo) => (
              <Text class="flex-1 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                {repo().name}
              </Text>
            )}
          </Each>
        </View>
        <Each of={controller.roles()}>
          {(role) => (
            <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
              <Text class="w-[25%] flex-none text-[13px] text-foreground">
                {role()}
              </Text>
              <Each of={controller.repos()} key={(repo) => repo.id}>
                {(repo) => (
                  <MatrixCell
                    role={role()}
                    repoId={repo().id}
                    repoName={repo().name}
                    access={accessOf(repo(), role())}
                    controller={controller}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
      <Text
        testID="repositories-matrix-note"
        class="text-[12px] text-muted-foreground"
      >
        Changes apply to agents started after the change.
      </Text>
    </View>
  );
}

function MatrixCell(props: {
  readonly role: string;
  readonly repoId: string;
  readonly repoName: string;
  readonly access: RepoAccess;
  readonly controller: RepositoriesController;
}) {
  const label = () => ACCESS_LABEL[props.access];
  return (
    <View class="flex-1">
      <Chip
        label={label()}
        icon={ACCESS_ICON[props.access]}
        selected={props.access === "write"}
        testID={`repositories-cell-${props.role}-${props.repoName}`}
        accessibilityLabel={`${props.role} access to ${props.repoName}: ${label()}`}
        onPress={() => {
          void props.controller.cycleAccess(props.repoId, props.role);
        }}
      />
    </View>
  );
}
