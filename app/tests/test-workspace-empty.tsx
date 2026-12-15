import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { AgentsSidebar, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

/** Empty agents list shows EmptyState. */
mount(() => (
  <Window id="main">
    <AgentsSidebar
      project={SAMPLE_WORKSPACE_PROJECT}
      agents={[]}
      selection={{ type: "feed" }}
    />
  </Window>
));
