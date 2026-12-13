import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { AgentsSidebar, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

/** Empty agents list shows EmptyState. */
mount(() => (
  <Window id="main">
    <AgentsSidebar
      projectName={SAMPLE_WORKSPACE_PROJECT.name}
      agents={[]}
      selection={{ type: "feed" }}
    />
  </Window>
));
