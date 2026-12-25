import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent } from "../src/generated";
import {
  createCommandsStore,
  sampleRun,
  sampleSnapshot,
} from "../src/features/commands";
import {
  AgentDetail,
  AgentsSidebar,
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  sortAgents,
  type WorkspaceSelection,
} from "../src/features/workspace";

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const FRONTEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

/**
 * Sidebar + detail with one running and one queued command waiting line.
 */
function Harness() {
  const ordered = sortAgents(SAMPLE_AGENTS);
  const selection = signal<WorkspaceSelection>({
    type: "agent",
    id: BACKEND,
  });
  const commands = createCommandsStore();
  commands.seed({
    runs: [
      sampleRun({
        id: "cmd-run",
        agent: BACKEND,
        argv: ["cargo", "test", "-p", "orders"],
        class: "test",
        status: { type: "running", pid: 4122 },
        progress: {
          type: "tests",
          passed: 12,
          failed: 0,
          skipped: 0,
          total: 40,
        },
        queuedAgo: 200_000,
        startedAgo: 190_000,
      }),
      sampleRun({
        id: "cmd-wait",
        agent: FRONTEND,
        argv: ["pnpm", "test:e2e", "--project=chromium"],
        class: "e2e",
        status: {
          type: "queued",
          position: 2,
          reason: { type: "memory", used_percent: 88 },
        },
        queuedAgo: 45_000,
      }),
    ],
    snapshot: sampleSnapshot({ ram: 88, cpu: 64, heavy: 2, queued: 1 }),
  });
  const selected = (): Agent | null => {
    const sel = selection();
    if (sel.type !== "agent") {
      return null;
    }
    return ordered.find((a) => a.id === sel.id) ?? null;
  };
  return (
    <View testID="agent-waiting-root" class="flex-1 flex-row">
      <AgentsSidebar
        project={SAMPLE_WORKSPACE_PROJECT}
        agents={ordered}
        selection={selection()}
        commandsStore={commands}
        onSelectCommands={() => undefined}
        onNavigate={(target) => selection.set({ type: target })}
        onSelect={(agent) => selection.set({ type: "agent", id: agent.id })}
      />
      <AgentDetail
        agent={selected()}
        commandsStore={commands}
        onSelectCommands={() => undefined}
      />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
