import { mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectsScreen, SAMPLE_PROJECTS } from "../src/features/projects";
import type { ProjectId } from "../src/generated";

/** Headless Projects list: mocked projects, no daemon. */
function Harness() {
  const current = signal<ProjectId | null>(SAMPLE_PROJECTS[0]!.id);
  return (
    <ProjectsScreen
      projects={SAMPLE_PROJECTS}
      currentProjectId={current()}
      onOpen={(project) => current.set(project.id)}
      onCreate={async () => undefined}
      pickFolder={async () => null}
    />
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
