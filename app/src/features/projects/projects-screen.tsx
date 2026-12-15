import { Scroll, View } from "nsh";
import { createProjectSheetState } from "./create-project-state";
import { CreateProjectSheet } from "./create-project-sheet";
import { ProjectsList } from "./projects-list";
import type { ProjectsScreenProps } from "./project-types";

export type {
  OnProjectCreated,
  PickFolderFn,
  ProjectCreatedOptions,
  ProjectsScreenProps,
} from "./project-types";

/**
 * Projects list / create / open. Styling via ui primitives.
 */
export function ProjectsScreen(props: ProjectsScreenProps) {
  const sheet = createProjectSheetState({
    client: props.client,
    onCreated: props.onCreated,
    pickFolder: props.pickFolder,
    existingProjects: () => props.projects ?? [],
    onOpenExisting: props.onOpen,
  });

  return (
    <View testID="projects-root" class="flex-1 bg-background">
      <Scroll class="flex-1" contentClass="items-center px-6 py-8">
        <ProjectsList
          projects={props.projects}
          error={props.error}
          loading={props.loading}
          currentProjectId={props.currentProjectId}
          onRefresh={props.onRefresh}
          onOpen={props.onOpen}
          onOpenSheet={sheet.openSheet}
          iconCache={props.iconCache}
          imageDataById={props.imageDataById}
        />
      </Scroll>
      <CreateProjectSheet sheet={sheet} />
    </View>
  );
}
