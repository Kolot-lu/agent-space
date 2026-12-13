import { Scroll, View } from "nsh";
import { createProjectSheetState } from "./create-project-state";
import { CreateProjectSheet } from "./create-project-sheet";
import { ProjectsList } from "./projects-list";
import type { ProjectsScreenProps } from "./project-types";

export type { CreateProjectInput, PickFolderFn, ProjectsScreenProps } from "./project-types";

/**
 * Projects list / create / open. Styling via ui primitives.
 */
export function ProjectsScreen(props: ProjectsScreenProps) {
  const sheet = createProjectSheetState({
    onCreate: props.onCreate,
    pickFolder: props.pickFolder,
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
        />
      </Scroll>
      <CreateProjectSheet sheet={sheet} />
    </View>
  );
}
