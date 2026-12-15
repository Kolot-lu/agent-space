import { mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  ProjectsScreen,
  SAMPLE_IMAGE_DATA_BY_ID,
  SAMPLE_PROJECTS,
} from "../src/features/projects";
import type { ProjectId } from "../src/generated";

/** Headless Projects list: mocked projects, no daemon. */
function Harness() {
  const current = signal<ProjectId | null>(SAMPLE_PROJECTS[0]!.id);
  return (
    <ProjectsScreen
      projects={SAMPLE_PROJECTS}
      currentProjectId={current()}
      imageDataById={SAMPLE_IMAGE_DATA_BY_ID}
      onOpen={(project) => current.set(project.id)}
      pickFolder={async () => null}
    />
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
