import { Text, View } from "nsh";
import { SelectField } from "../../ui";
import {
  ACCESS_OPTIONS,
  accessText,
  defaultAccess,
  effectiveAccess,
  type EffectiveAccess,
} from "./repo-access";
import type { RepoAccess } from "../../generated";
import type { RepositoriesController } from "./repositories-controller";

/** Role ↔ repository matrix: each cell picks the default, Write, Read or None. */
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
          Pick Write, Read or None for each role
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
                    access={effectiveAccess(controller.repos(), repo(), role())}
                    fallback={defaultAccess(controller.repos(), repo(), role())}
                    controller={controller}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
      <If when={controller.restartRole() != null}>
        <Text testID="repositories-matrix-note" class="text-[12px] text-muted-foreground">
          {`Open ${controller.restartRole()} agents get the change the next time they start.`}
        </Text>
      </If>
    </View>
  );
}

function MatrixCell(props: {
  readonly role: string;
  readonly repoId: string;
  readonly repoName: string;
  readonly access: EffectiveAccess;
  /** What picking the default would give. */
  readonly fallback: RepoAccess;
  readonly controller: RepositoriesController;
}) {
  const label = () => `${props.role} access to ${props.repoName}: ${accessText(props.access)}`;
  const value = () => (props.access.chosen ? props.access.access : "default");
  const options = () => [
    { value: "default", label: accessText({ access: props.fallback, chosen: false }) },
    ...ACCESS_OPTIONS,
  ];
  return (
    <View class="flex-1 min-w-0 pr-2">
      <SelectField
        label={label()}
        hideLabel
        value={value()}
        options={options()}
        testID={`repositories-cell-${props.role}-${props.repoName}`}
        onChange={(next) => {
          if (next === value()) {
            return;
          }
          if (next === "default") {
            void props.controller.resetAccess(props.repoId, props.role);
          } else {
            void props.controller.setAccess(props.repoId, props.role, next as RepoAccess);
          }
        }}
      />
    </View>
  );
}
