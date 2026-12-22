import { Text, View, signal } from "nsh";
import {
  Button,
  EmptyState,
  LoadingIndicator,
  Panel,
  SegmentedControl,
} from "../../ui";
import type { ProjectsScreenProps } from "./project-types";
import type { ProjectsViewProps } from "./project-view-props";
import { ProjectsGrid, ProjectsTable } from "./projects-views";

type ProjectsLayout = "table" | "grid";

type ProjectsListProps = Pick<
  ProjectsScreenProps,
  | "projects"
  | "error"
  | "loading"
  | "currentProjectId"
  | "onRefresh"
  | "onOpen"
  | "iconCache"
  | "imageDataById"
  | "deviceOfProject"
> & {
  readonly onOpenSheet: () => void;
};

/**
 * Header, layout toggle, error/empty/list panel.
 */
export function ProjectsList(props: ProjectsListProps) {
  const layout = signal<ProjectsLayout>("table");
  const hasProjects = () =>
    props.projects != null && props.projects.length > 0;
  const showLoading = () =>
    props.projects == null && props.loading === true;
  const showEmpty = () =>
    props.projects != null &&
    props.projects.length === 0 &&
    props.loading !== true;

  function countLabel(): string {
    const list = props.projects;
    if (list == null) {
      return "Loading projects…";
    }
    return `${list.length} project${list.length === 1 ? "" : "s"}`;
  }

  function panelClass(): string {
    if (hasProjects()) {
      return "overflow-hidden";
    }
    return "overflow-hidden min-h-[220px]";
  }

  function viewProps(): ProjectsViewProps {
    return {
      projects: props.projects ?? [],
      currentProjectId: props.currentProjectId,
      onOpen: props.onOpen,
      iconCache: props.iconCache,
      imageDataById: props.imageDataById,
      deviceOfProject: props.deviceOfProject,
    };
  }

  return (
    <View class="w-full max-w-[960px] gap-5">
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
        <SegmentedControl
          testID="projects-layout"
          accessibilityLabel="Layout"
          value={layout()}
          onChange={(value) => layout.set(value)}
          options={[
            { value: "table", label: "Table" },
            { value: "grid", label: "Grid" },
          ]}
        />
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
        <Panel testID="projects-panel" class={panelClass()}>
          <If when={showLoading()}>
            <View testID="projects-loading-state" class="px-3.5 py-8">
              <LoadingIndicator label="Loading projects" />
            </View>
          </If>

          <If when={showEmpty()}>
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

          <If when={hasProjects() && layout() === "table"}>
            <ProjectsTable {...viewProps()} />
          </If>

          <If when={hasProjects() && layout() === "grid"}>
            <ProjectsGrid {...viewProps()} />
          </If>
        </Panel>
      </If>
    </View>
  );
}
