import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectsScreen } from "../src/features/projects";

/** Headless empty Projects list. */
mount(() => (
  <Window id="main">
    <ProjectsScreen projects={[]} pickFolder={async () => null} onCreated={async () => undefined} />
  </Window>
));
