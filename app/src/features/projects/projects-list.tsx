import { Text, View } from "nsh";
import type { Project, ProjectId } from "../../generated";
import { Badge, Button, EmptyState, ListItem, Panel } from "../../ui";
import { primaryRepoPath } from "./project-paths";
import type { ProjectsScreenProps } from "./project-types";

type ProjectsListProps = Pick<
  ProjectsScreenProps,
  "projects" | "error" | "loading" | "currentProjectId" | "onRefresh" | "onOpen"
> & {
  readonly onOpenSheet: () => void;
};

/**
 * Header, current-project chip, error/empty/list panel.
 */
export function ProjectsList(props: ProjectsListProps) {
  function countLabel(): string {
    const list = props.projects;
    if (list == null) {
      return "Loading projects…";
    }
    return `${list.length} project${list.length === 1 ? "" : "s"}`;
  }

  function currentName(): string {
    const id = props.currentProjectId;
    if (id == null) {
      return "";
    }
    return props.projects?.find((p) => p.id === id)?.name ?? id;
  }

  function isSelected(id: ProjectId): boolean {
    return props.currentProjectId != null && props.currentProjectId === id;
  }

  return (
    <View class="w-full max-w-[860px] gap-5">
      <View class="flex-row items-center gap-3 flex-wrap">
        <View class="flex-1 gap-1 min-w-[200px]">
          <Text
            testID="projects-title"
            class="text-[20px] leading-[26px] font-semibold text-foreground"
          >
            Projects
          </Text>
          <Text testID="projects-subtitle" class="text-[13px] leading-[18px] text-muted-foreground">
            {countLabel()}
          </Text>
        </View>
        <Button
          label="Refresh"
          size="sm"
          testID="projects-refresh"
          onPress={props.onRefresh}
          disabled={props.loading === true}
          busy={props.loading === true}
        />
        <Button label="New project" variant="primary" testID="projects-new" onPress={props.onOpenSheet} />
      </View>

      <If when={props.currentProjectId != null}>
        <View testID="projects-current" class="flex-row items-center gap-2">
          <Badge status="running" label="Open" />
          <Text class="text-[13px] text-muted-foreground">{currentName()}</Text>
        </View>
      </If>

      <If when={props.error != null && props.error !== ""}>
        <Panel class="min-h-[220px]">
          <EmptyState
            testID="projects-error"
            title="Daemon unreachable"
            description={props.error ?? undefined}
            action={
              <Button
                label="Retry"
                variant="primary"
                testID="projects-retry"
                onPress={props.onRefresh}
              />
            }
          />
        </Panel>
      </If>

      <If when={props.error == null || props.error === ""}>
        <Panel testID="projects-panel" class="overflow-hidden min-h-[220px]">
          <If when={props.projects == null && props.loading === true}>
            <EmptyState
              testID="projects-loading-state"
              title="Loading projects"
              description="Asking the daemon for the project list."
            />
          </If>

          <If when={props.projects != null && props.projects.length === 0 && props.loading !== true}>
            <EmptyState
              testID="projects-empty"
              title="No projects yet"
              description="Create a project from a git folder to get started."
              action={
                <Button
                  label="New project"
                  variant="primary"
                  testID="projects-empty-new"
                  onPress={props.onOpenSheet}
                />
              }
            />
          </If>

          <If when={props.projects != null && props.projects.length > 0}>
            <Each of={props.projects ?? []} key={(p: Project) => p.id}>
              {(project) => (
                <ListItem
                  testID={`projects-row-${project().id}`}
                  title={project().name}
                  subtitle={primaryRepoPath(project())}
                  selected={isSelected(project().id)}
                  onPress={() => props.onOpen?.(project())}
                  trailing={
                    isSelected(project().id) ? <Badge status="running" label="Open" /> : undefined
                  }
                />
              )}
            </Each>
          </If>
        </Panel>
      </If>
    </View>
  );
}
