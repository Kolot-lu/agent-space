import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentStatus, Command, Message } from "../src/generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { sampleRun } from "../src/features/commands";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const STATUS: Record<string, AgentStatus> = {
  coordinator: { type: "stopped" },
  backend: { type: "stopped" },
  frontend: { type: "asleep" },
  tests: { type: "failed", reason: "the provider did not answer" },
};

const PRESENT: Agent[] = SAMPLE_AGENTS.map((agent) => ({
  ...agent,
  project_id: SAMPLE_WORKSPACE_PROJECT.id,
  status: STATUS[agent.name]!,
}));

/** Removed before the window opened: only its name is left. */
const PAST: Agent = {
  ...PRESENT.find((agent) => agent.name === "backend")!,
  id: "99999999-9999-4999-8999-999999999999",
  name: "old-core",
  removed_at: 1_700_000_000_000,
};

const MESSAGE: Message = {
  id: "00000000-0000-4000-8000-000000000001",
  project_id: SAMPLE_WORKSPACE_PROJECT.id,
  from: { type: "agent", id: PAST.id },
  to: { type: "role", name: "backend" },
  kind: "note",
  subject: "Handed over",
  body: "Done before I left.",
  created_at: 1_700_000_000_000,
};

/**
 * Workspace over a fake daemon: `backend` removes at once, `frontend` has unsaved work,
 * `tests` is refused. The last command sent is shown.
 */
function Harness() {
  const removed = signal<readonly string[]>([]);
  const sent = signal("");
  const fake = createFakeWorkspaceClient((command: Command) => {
    if (command.type === "list_agents") {
      const gone = untracked(() => removed());
      const present = PRESENT.filter((agent) => !gone.includes(agent.id));
      return {
        type: "agents",
        agents: command.include_removed === true ? [...present, PAST] : present,
      };
    }
    if (command.type === "list_messages") {
      return { type: "messages", messages: [MESSAGE] };
    }
    if (command.type !== "remove_agent") {
      return null;
    }
    const agent = PRESENT.find((item) => item.id === command.agent)!;
    sent.set(`remove:${agent.name}:${command.confirm === true ? "confirmed" : "first"}`);
    if (agent.name === "tests") {
      return { failure: "tasks wait for approval: Cart page" };
    }
    if (agent.name === "frontend" && command.confirm !== true) {
      return {
        type: "agent_removal",
        removal: {
          removed: false,
          unsaved: [
            {
              repo: SAMPLE_WORKSPACE_PROJECT.repos[0]!.id,
              path: "/work/frontend",
              branch: "kas/frontend",
              files: ["src/a.ts", "src/b.ts"],
              file_count: 5,
              commits: ["feat: cart"],
              commit_count: 1,
              problem: null,
            },
          ],
          running: [
            sampleRun({
              id: "run-1",
              agent: agent.id,
              argv: ["cargo", "test"],
              class: "test",
              status: { type: "running", pid: 42 },
              queuedAgo: 1000,
            }),
          ],
        },
      };
    }
    removed.set([...removed(), agent.id]);
    drop(agent.id);
    return { type: "agent_removal", removal: { removed: true, unsaved: [], running: [] } };
  });
  function drop(id: string): void {
    queueMicrotask(() => fake.client.inject({ type: "agent_deleted", id }));
  }

  return (
    <View class="flex-1">
      <View class="flex-row gap-2 flex-none">
        <Button
          testID="remove-elsewhere"
          label="Another window removes backend soon"
          onPress={() => {
            // Late enough for the question to be open by then.
            setTimeout(() => drop(PRESENT.find((agent) => agent.name === "backend")!.id), 600);
          }}
        />
        <Text testID="remove-sent">{sent()}</Text>
      </View>
      <If when={fake.ready()}>
        <View class="flex-1 min-h-0">
          <WorkspaceScreen
            project={SAMPLE_WORKSPACE_PROJECT}
            client={fake.client}
            onBack={() => undefined}
          />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
