import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient, type DaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, Project } from "../src/generated";
import { ChangesPage, createChangesSection } from "../src/features/changesets";
import { ProjectSettingsShell } from "../src/features/settings";
import { PreviewPanel } from "../src/features/preview";
import { TasksScreen } from "../src/features/tasks";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { Button } from "../src/ui";
import { answerChangesPage } from "./changes-page-fake";
import { bindTasksReviewFakeDaemon } from "./tasks-review-fake-daemon";
import { INITIAL_REVIEW_TASKS, REVIEW_TASK_CLEAN } from "./tasks-review-sample";

const VIEWS = ["tasks", "agents", "history", "changes", "general", "repositories", "mcp", "skills", "storage", "secrets", "integrations", "autonomy", "preview"] as const;

/**
 * Counts every command the task and project views send while the same task and project
 * are saved again as new objects, and which client the preview panel talks to.
 */
/** A task of another role, so the role filter has something to hide. */
const OTHER_ROLE_TASK = {
  ...INITIAL_REVIEW_TASKS.find((task) => task.id === REVIEW_TASK_CLEAN)!,
  id: "99999999-9999-4999-8999-999999999999",
  title: "Task of another role",
  role: "tests",
};

function Harness() {
  const project = signal<Project>(SAMPLE_WORKSPACE_PROJECT);
  const tasks = signal([...INITIAL_REVIEW_TASKS, OTHER_ROLE_TASK]);
  const view = signal<(typeof VIEWS)[number]>("tasks");
  const ready = signal(false);
  const reads = signal<Readonly<Record<string, number>>>({});
  const replacedReads = signal(0);
  const socket = new FakeWebSocket({ autoOpen: true });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const daemon = bindTasksReviewFakeDaemon({
    socket,
    agents: SAMPLE_AGENTS,
    project: SAMPLE_WORKSPACE_PROJECT,
    withPlan: true,
    onReady: () => ready.set(true),
  });
  const answered = socket.send.bind(socket);
  socket.send = (data: string) => {
    const message = JSON.parse(data) as ClientMessage;
    if (message.type !== "request") {
      answered(data);
      return;
    }
    const type = message.command.type;
    // Sent from inside effects, which must not write signals themselves.
    queueMicrotask(() => reads.update((all) => ({ ...all, [type]: (all[type] ?? 0) + 1 })));
    const output = answerChangesPage(message.command, true);
    if (output == null) {
      answered(data);
      return;
    }
    queueMicrotask(() =>
      socket.simulateMessage(
        JSON.stringify({ type: "response", id: message.id, outcome: { status: "success", output } }),
      ),
    );
  };
  client.start();
  const previewClient = signal<DaemonClient>(client);

  /** Gives the preview panel a second client, as the app does after it replaces one. */
  function replaceClient(): void {
    const next = new FakeWebSocket({ autoOpen: true });
    const replacement = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => next as unknown as WebSocket,
    });
    bindTasksReviewFakeDaemon({
      socket: next,
      agents: SAMPLE_AGENTS,
      onReady: () => previewClient.set(replacement),
      onCommand: (type) => {
        if (type === "list_preview_servers") {
          queueMicrotask(() => replacedReads.update((count) => count + 1));
        }
      },
    });
    replacement.start();
  }

  function save(): void {
    project.set({ ...project(), name: `${project().name}!` });
    daemon.setProject(project());
    tasks.set(tasks().map((task) => (task.id === REVIEW_TASK_CLEAN ? { ...task } : task)));
  }

  const listed = (): string =>
    Object.entries(reads())
      .map(([type, count]) => `${type}=${count}`)
      .sort()
      .join(" ");

  return (
    <View class="flex-1">
      <View class="flex-row flex-wrap items-center gap-2 px-2 py-1 flex-none">
        <Button label="Save" size="sm" testID="harness-resave" onPress={save} />
        <Button label="Replace client" size="sm" testID="harness-replace-client" onPress={replaceClient} />
        <Each of={[...VIEWS]} key={(name) => name}>
          {(name) => (
            <Button label={name()} size="sm" testID={`harness-view-${name()}`} onPress={() => view.set(name())} />
          )}
        </Each>
        <Text>{`reads ${listed()}`}</Text>
        <Text>{`replacement preview reads ${replacedReads()}`}</Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <If when={view() === "tasks"}>
            <TasksScreen
              project={project()}
              tasks={tasks()}
              agents={SAMPLE_AGENTS}
              client={client}
            />
          </If>
          <If when={view() === "agents"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="agents" />
          </If>
          <If when={view() === "history"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="history" />
          </If>
          <If when={view() === "general"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="general" />
          </If>
          <If when={view() === "repositories"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="repositories" />
          </If>
          <If when={view() === "mcp"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="mcp" />
          </If>
          <If when={view() === "skills"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="skills" />
          </If>
          <If when={view() === "storage"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="storage" />
          </If>
          <If when={view() === "secrets"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="secrets" />
          </If>
          <If when={view() === "integrations"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="integrations" />
          </If>
          <If when={view() === "autonomy"}>
            <ProjectSettingsShell client={client} project={project()} initialSection="autonomy" />
          </If>
          <If when={view() === "preview"}>
            <PreviewPanel client={previewClient()} agent={SAMPLE_AGENTS[0]!.id} active />
          </If>
          <If when={view() === "changes"}>
            <Changes />
          </If>
        </View>
      </If>
    </View>
  );

  /** The Changes page with the sidebar binding that counts what waits. */
  function Changes() {
    createChangesSection({
      client: () => client,
      project: () => project().id,
      show: () => undefined,
    });
    return <ChangesPage client={client} project={project().id} onClose={() => undefined} />;
  }
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
