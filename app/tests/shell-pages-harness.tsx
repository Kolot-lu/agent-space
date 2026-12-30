import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_COMMANDS_NORMAL, sampleSnapshot } from "../src/features/commands";
import { SAMPLE_DOCTOR_REPORT } from "../src/features/doctor";
import type { AppSettingsSection } from "../src/features/settings";
import { SAMPLE_SETUP_STATUSES } from "../src/features/providers";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { Agent, Command, CommandOutput, CommandRun, Project } from "../src/generated";
import type { AppScreen } from "../src/shell/app-session";
import { AppShell } from "../src/shell/app-shell";
import { createAppSession } from "../src/shell/app-session";
import { createFakeDevice } from "../src/shell/devices/fake-device";
import { defaultResourceView } from "./resources-default-view";
import { SAMPLE_SESSION_POLICY } from "./resources-fake-daemon";

/** Five projects so the sidebar has to cut its list to three. */
const OTHERS: Project[] = [
  { name: "landing", desc: "Marketing site with pricing and signup pages.", at: 4 },
  { name: "agent-space", desc: "Desktop app that runs teams of AI coding agents.", at: 3 },
  { name: "billing", desc: "Invoices and payouts.", at: 2 },
  { name: "docs-site", desc: "Public documentation.", at: 1 },
].map((item, index) => ({
  ...SAMPLE_WORKSPACE_PROJECT,
  id: `0000000${index + 1}-0000-4000-8000-000000000000`,
  name: item.name,
  description: item.desc,
  root: `/Users/me/code/${item.name}`,
  created_at: 1_700_000_000_000 - item.at * 86_400_000,
  icon: { kind: "monogram" },
  repos: [],
}));

export const SHELL_PROJECTS: Project[] = [SAMPLE_WORKSPACE_PROJECT, ...OTHERS];

const AGENT_BY_SAMPLE: Record<string, string> = {
  "agent-frontend": "frontend",
  "agent-backend": "backend",
  "agent-tests": "tests",
};

/** Sample command runs moved onto the sample project and its agents. */
function shellRuns(agents: readonly Agent[]): CommandRun[] {
  return SAMPLE_COMMANDS_NORMAL.map((run) => {
    const name = run.agent == null ? undefined : AGENT_BY_SAMPLE[run.agent];
    const agent = agents.find((a) => a.name === name);
    return { ...run, project: SAMPLE_WORKSPACE_PROJECT.id, agent: agent?.id };
  });
}

export function shellAnswer(command: Command): CommandOutput {
  switch (command.type) {
    case "list_projects":
      return { type: "projects", projects: SHELL_PROJECTS };
    case "list_agents":
      return { type: "agents", agents: [...SAMPLE_AGENTS] };
    case "list_tasks":
      return { type: "tasks", tasks: [] };
    case "list_messages":
      return { type: "messages", messages: [] };
    case "list_pending_permissions":
      return { type: "permissions", requests: [] };
    case "list_providers":
      return { type: "providers", providers: [...SAMPLE_PROVIDERS] };
    case "get_resources":
      return { type: "resources", view: defaultResourceView() };
    case "list_commands":
      return { type: "commands", commands: shellRuns(SAMPLE_AGENTS) };
    case "get_system_load":
      return {
        type: "system_load",
        snapshot: sampleSnapshot({ ram: 62, cpu: 41, heavy: 2, queued: 2 }),
      };
    case "doctor":
      return { type: "doctor", report: SAMPLE_DOCTOR_REPORT };
    case "get_autonomy":
      return {
        type: "autonomy",
        policy: { mode: "semi", max_consecutive_failures: 3, budget: {} },
        state: { kind: "running", since: 1 },
        tokens_used: 0,
        minutes_used: 0,
      };
    case "provider_statuses":
      return {
        type: "provider_statuses",
        statuses: [SAMPLE_SETUP_STATUSES.ready!, SAMPLE_SETUP_STATUSES.not_installed!],
      };
    case "list_feed":
      return { type: "feed", entries: [] };
    case "list_reports":
      return { type: "reports", reports: [] };
    case "list_questions":
      return { type: "questions", questions: [] };
    case "tail_events":
      return { type: "agent_events", events: [] };
    case "get_session_policy":
      return { type: "session_policy", policy: SAMPLE_SESSION_POLICY, auto_cap: 6 };
    default:
      return { type: "done" };
  }
}

export type ShellPagesOptions = {
  readonly screen: AppScreen;
  /** Open the sample project (its sidebar section shows). */
  readonly openProject?: boolean;
  /** Settings section to open when `screen` is "settings" (default Resources). */
  readonly section?: AppSettingsSection;
};

/**
 * Whole app shell on a fake local daemon: five projects, the sample agents and command runs.
 */
export function mountShellPages(options: ShellPagesOptions): void {
  function Harness() {
    const ready = signal(false);
    const fake = createFakeDevice({ answer: shellAnswer });
    fake.client.start();
    const session = createAppSession();
    session.doctorLoading.set(false);
    session.report.set(SAMPLE_DOCTOR_REPORT);
    session.providers.set([...SAMPLE_PROVIDERS]);
    session.providerSetup.seed([SAMPLE_SETUP_STATUSES.ready!]);
    session.status.set("open");
    session.localClient.set(fake.client);
    session.clientRef.set(fake.client);
    session.projects.set([...SHELL_PROJECTS]);
    session.recentProjects.touch(OTHERS[1]!.id);
    // Pages request data as they mount: show them once the fake daemon said welcome.
    setTimeout(() => {
      fake.welcome();
      setTimeout(() => {
        if (options.openProject === true) {
          session.openProject(SAMPLE_WORKSPACE_PROJECT);
        }
        if (options.screen === "settings") {
          session.openSettings(options.section ?? "resources");
        } else if (options.screen !== "workspace") {
          session.screen.set(options.screen);
        }
        session.commands.seed({
          runs: shellRuns(SAMPLE_AGENTS),
          snapshot: sampleSnapshot({ ram: 62, cpu: 41, heavy: 2, queued: 2 }),
        });
        ready.set(true);
      }, 20);
    }, 5);
    return (
      <View testID="shell-pages-harness" class="flex-1 bg-background">
        <If when={ready()}>
          <AppShell session={session} />
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
