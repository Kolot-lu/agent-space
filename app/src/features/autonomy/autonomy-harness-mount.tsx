import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../../api";
import { PROTOCOL_VERSION } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type {
  AutonomyMode,
  AutonomyPolicy,
  AutonomyState,
  ClientMessage,
  Command,
  CommandOutput,
  Event,
  Project,
  RequestId,
} from "../../generated";
import { SAMPLE_PROJECTS } from "../projects/sample-projects";
import { ProjectSettingsShell } from "../settings/project-settings-shell";
import {
  FEED_PROJECT,
  FEED_RUNNING,
  FEED_STOPPED,
} from "../workspace/feed/feed-fixtures";
import { TopBar } from "../../shell/top-bar";
import { Button } from "../../ui";

export type AutonomyHarnessView = "switch" | "settings" | "topbar" | "switcher";

export type AutonomyHarnessOptions = {
  readonly view: AutonomyHarnessView;
  readonly stopped?: boolean;
  readonly budget?: boolean;
  readonly delaySet?: boolean;
  readonly failLanding?: boolean;
  readonly tools?: boolean;
};

const LANDING = SAMPLE_PROJECTS[1]!;
const BUDGET_POLICY: AutonomyPolicy = {
  mode: "manual",
  max_consecutive_failures: 3,
  budget: { max_tokens: 5_000_000, max_minutes: 60 },
};
const PLAIN_POLICY: AutonomyPolicy = {
  mode: "manual",
  max_consecutive_failures: 3,
  budget: {},
};

/**
 * Fake-daemon harness for the autonomy switch, settings page and switcher.
 */
export function mountAutonomyHarness(options: AutonomyHarnessOptions): void {
  const showTools = options.tools !== false;

  function Harness() {
    const fake = createAutonomyFake(options);
    const projects: readonly Project[] = [FEED_PROJECT, LANDING];
    return (
      <View class="flex-1 bg-background">
        <If when={showTools}>
          <HarnessTools fake={fake} />
        </If>
        <If when={fake.ready()}>
          <If when={options.view === "settings"}>
            <ProjectSettingsShell
              client={fake.client}
              project={FEED_PROJECT}
              initialSection="autonomy"
            />
          </If>
          <If when={options.view !== "settings"}>
            <TopBar
              screen="workspace"
              status="open"
              detail=""
              showBrand
              devMode={false}
              showProjects
              project={FEED_PROJECT}
              projects={projects}
              client={fake.client}
              showQuickSwitcher
              projectSwitcherOpen={options.view === "switcher"}
              onProviders={() => undefined}
              onSettings={() => undefined}
              onGallery={() => undefined}
              onProjects={() => undefined}
              onPanic={() => undefined}
            />
          </If>
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="autonomy-harness">
      <Harness />
    </Window>
  ));
}

function HarnessTools(props: { readonly fake: AutonomyFake }) {
  return (
    <View class="gap-1 border-b border-border flex-none">
      <View class="flex-row flex-wrap items-center gap-2 px-2 py-1">
        <Button
          label="Remote auto"
          size="sm"
          testID="autonomy-harness-remote"
          onPress={() => props.fake.remoteAuto()}
        />
        <Button
          label="Delay off"
          size="sm"
          testID="autonomy-harness-delay-off"
          onPress={() => props.fake.delaySet.set(false)}
        />
      </View>
      <Text testID="autonomy-harness-log" class="px-2 text-[11px] text-fg-3">
        {props.fake.commandLog() === "" ? "no-command" : props.fake.commandLog()}
      </Text>
    </View>
  );
}

type AutonomyFake = {
  readonly client: ReturnType<typeof createDaemonClient>;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
  readonly delaySet: { set: (value: boolean) => void };
  remoteAuto: () => void;
};

function createAutonomyFake(options: AutonomyHarnessOptions): AutonomyFake {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const commandLog = signal("");
  const delaySet = signal(options.delaySet === true);
  const policies = signal<Record<string, AutonomyPolicy>>({
    [FEED_PROJECT.id]: options.budget === true ? BUDGET_POLICY : PLAIN_POLICY,
    [LANDING.id]: PLAIN_POLICY,
  });
  const states = signal<Record<string, AutonomyState>>({
    [FEED_PROJECT.id]: options.stopped === true ? FEED_STOPPED : FEED_RUNNING,
    [LANDING.id]: FEED_STOPPED,
  });
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const send = socket.send.bind(socket);
  socket.send = (payload: string) => {
    send(payload);
    void onSocketPayload(payload);
  };

  function post(body: unknown): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(body)));
  }

  function succeed(id: RequestId, output: CommandOutput): void {
    post({ type: "response", id, outcome: { status: "success", output } });
  }

  function emit(event: Event): void {
    post({ type: "event", event });
  }

  async function onSocketPayload(payload: string): Promise<void> {
    const parsed = readClientMessage(payload);
    if (parsed == null) {
      return;
    }
    if (parsed.type === "hello") {
      post({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      Promise.resolve().then(() => ready.set(true));
      return;
    }
    if (parsed.type !== "request") {
      return;
    }
    commandLog.update((prev) => appendLog(prev, parsed.command));
    await answer(parsed.id, parsed.command);
  }

  async function answer(id: RequestId, command: Command): Promise<void> {
    if (command.type === "get_autonomy") {
      if (options.failLanding === true && command.project === LANDING.id) {
        post({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: { code: "internal", message: "autonomy unavailable" },
          },
        });
        return;
      }
      succeed(id, {
        type: "autonomy",
        policy: untracked(() => policies()[command.project] ?? PLAIN_POLICY),
        state: untracked(() => states()[command.project] ?? FEED_RUNNING),
        tokens_used: 1_200_000,
        minutes_used: 34,
      });
      return;
    }
    if (command.type === "set_autonomy_policy") {
      if (untracked(() => delaySet())) {
        await pause(250);
      }
      policies.update((current) => ({
        ...current,
        [command.project]: command.policy,
      }));
      succeed(id, { type: "done" });
      emit({ type: "autonomy_changed", project: command.project });
      return;
    }
    if (command.type === "pause_autonomy" || command.type === "resume_autonomy") {
      states.update((current) => ({
        ...current,
        [command.project]:
          command.type === "pause_autonomy" ? FEED_STOPPED : FEED_RUNNING,
      }));
      succeed(id, { type: "done" });
      emit({ type: "autonomy_changed", project: command.project });
      return;
    }
    if (command.type === "get_reviewer_policy") {
      succeed(id, { type: "reviewer_policy", policy: { enabled: false } });
      return;
    }
    if (command.type === "list_providers") {
      succeed(id, { type: "providers", providers: [] });
      return;
    }
    succeed(id, { type: "done" });
  }

  client.start();
  return {
    client,
    ready: () => ready(),
    commandLog: () => commandLog(),
    delaySet: { set: (value) => delaySet.set(value) },
    remoteAuto: () => {
      policies.update((current) => ({
        ...current,
        [FEED_PROJECT.id]: {
          ...(untracked(() => policies()[FEED_PROJECT.id]) ?? PLAIN_POLICY),
          mode: "auto" satisfies AutonomyMode,
        },
      }));
      emit({ type: "autonomy_changed", project: FEED_PROJECT.id });
    },
  };
}

function readClientMessage(payload: string): ClientMessage | null {
  try {
    return JSON.parse(payload) as ClientMessage;
  } catch {
    return null;
  }
}

function appendLog(prev: string, command: Command): string {
  const line = JSON.stringify(command);
  return prev === "" ? line : `${prev}\n${line}`;
}

function pause(ms: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}
