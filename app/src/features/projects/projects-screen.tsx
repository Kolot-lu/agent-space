import { Scroll, View, effect, untracked } from "nsh";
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
  const clientNow = () =>
    (props.targetDevice != null ? props.clientFor?.(props.targetDevice) : null) ??
    props.client ??
    null;
  const sheet = createProjectSheetState({
    client: props.client,
    getClient: clientNow,
    onCreated: props.onCreated,
    pickFolder: props.pickFolder,
    existingProjects: () =>
      (props.projects ?? []).filter(
        (p) =>
          props.deviceOfProject == null ||
          props.targetDevice == null ||
          props.deviceOfProject(p)?.id === props.targetDevice,
      ),
    onOpenExisting: props.onOpen,
  });

  effect(() => {
    if (props.openCreate !== true) {
      return;
    }
    untracked(() => {
      sheet.openSheet();
      props.onOpenCreateApplied?.();
    });
  });

  // A view-only device cannot take a new project: the sheet starts on this computer.
  effect(() => {
    if (!sheet.sheetOpen()) {
      return;
    }
    const chosen = untracked(() => props.devices?.find((d) => d.id === props.targetDevice));
    const local = untracked(() => props.devices?.find((d) => !d.remote));
    if (chosen?.viewOnly === true && local != null) {
      queueMicrotask(() => {
        props.onTargetDeviceChange?.(local.id);
        sheet.deviceChanged();
      });
    }
  });

  const showDevices = (): boolean => (props.devices?.length ?? 0) > 1;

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
          deviceOfProject={showDevices() ? props.deviceOfProject : undefined}
        />
      </Scroll>
      <CreateProjectSheet
        sheet={sheet}
        devices={showDevices() ? props.devices : undefined}
        targetDevice={props.targetDevice}
        onTargetDeviceChange={(id) => {
          props.onTargetDeviceChange?.(id);
          sheet.deviceChanged();
        }}
      />
    </View>
  );
}
