import { Text, View } from "nsh";
import { Chip } from "../../ui";
import type { RepositoriesController } from "./repositories-controller";

/** Role ↔ repository Write/None matrix. Read access is not in this release. */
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
          Click a cell to switch Write or None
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
                    write={(repo().roles ?? []).includes(role())}
                    controller={controller}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

function MatrixCell(props: {
  readonly role: string;
  readonly repoId: string;
  readonly repoName: string;
  readonly write: boolean;
  readonly controller: RepositoriesController;
}) {
  const label = () => (props.write ? "Write" : "None");
  return (
    <View class="flex-1">
      <Chip
        label={label()}
        icon={props.write ? "pencil" : "minus"}
        selected={props.write}
        testID={`repositories-cell-${props.role}-${props.repoName}`}
        accessibilityLabel={`${props.role} access to ${props.repoName}: ${label()}`}
        onPress={() => {
          void props.controller.toggleRole(props.repoId, props.role);
        }}
      />
    </View>
  );
}
