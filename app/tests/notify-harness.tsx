import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createFakeSidecar, deviceOps } from "../src/api";
import { SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type { Command, CommandOutput, Project, QuestionDto } from "../src/generated";
import { createAppSession } from "../src/shell/app-session";
import { AppShell } from "../src/shell/app-shell";
import { createFakeDevice, type FakeDevice } from "../src/shell/devices/fake-device";
import { VPS, permission, question } from "../src/shell/devices/fixtures";
import { LOCAL_DEVICE } from "../src/shell/devices/model";
import type { NotificationPermission } from "../src/shell/notifications/ports";
import { Button } from "../src/ui";
import { shellAnswer } from "./shell-pages-harness";

const project = (id: string, name: string): Project => ({
  ...SAMPLE_WORKSPACE_PROJECT,
  id,
  name,
  repos: [],
});
const LOCAL_PROJECT = project("10000000-0000-4000-8000-000000000000", "desk");
const SECOND_PROJECT = project("30000000-0000-4000-8000-000000000000", "site");
const REMOTE_PROJECT = project("20000000-0000-4000-8000-000000000000", "shop-api");

const pause = () => new Promise((resolve) => setTimeout(resolve, 60));

/** The app with a question on this computer and a permission and a question on another. */
export function mountNotify(
  os: NotificationPermission,
  /** Projects of this computer, each with one question; no other device when set. */
  onlyLocal?: number,
): void {
  function Harness() {
    const ready = signal(false);
    const badge = signal("none");
    const asked = signal(0);
    const questions = {
      local: [
        question("q-local", LOCAL_PROJECT.id, "Which port?", 1_000),
        ...(onlyLocal === 2 ? [question("q-site", SECOND_PROJECT.id, "Which domain?", 1_500)] : []),
      ] as QuestionDto[],
      vps: [question("q-vps", REMOTE_PROJECT.id, "Which region?", 2_000)] as QuestionDto[],
    };
    const daemon = (where: "local" | "vps", own: Project) => (command: Command): CommandOutput => {
      switch (command.type) {
        case "list_projects":
          return {
            type: "projects",
            projects: where === "local" && onlyLocal != null ? [own, SECOND_PROJECT] : [own],
          };
        case "list_questions":
          return {
            type: "questions",
            questions: questions[where].filter((q) => q.project === command.project),
          };
        case "list_pending_permissions":
          if (command.project !== own.id) {
            return { type: "permissions", requests: [] };
          }
          return {
            type: "permissions",
            requests: where === "vps" ? [permission("p1", "agent-1", "Run tests", 3_000)] : [],
          };
        default:
          return shellAnswer(command);
      }
    };
    const start = (fake: FakeDevice): FakeDevice => {
      fake.client.start();
      setTimeout(() => fake.welcome(), 10);
      return fake;
    };
    const local = start(createFakeDevice({ answer: daemon("local", LOCAL_PROJECT) }));
    const sidecar = createFakeSidecar({
      devices: [VPS],
      statuses: { [VPS.id]: { state: "online", path: "ssh", rtt_ms: 38 } },
    });
    const stored = new Map<string, string>();
    const session = createAppSession(
      undefined,
      {
        connect: async () => (onlyLocal == null ? { sidecar, token: "t" } : null),
        createClient: (device, hooks) =>
          start(
            createFakeDevice({
              device: device.id,
              answer: daemon("vps", REMOTE_PROJECT),
              onWelcome: hooks.onWelcome,
              onOutcome: hooks.onOutcome,
            }),
          ).client,
      },
      {
        notifications: {
          permission: async () => os,
          requestPermission: async () => {
            asked.set(asked() + 1);
            return "granted";
          },
          show: async () => true,
          onPress: () => () => undefined,
          setBadge: async (count) => badge.set(String(count)),
        },
        storage: {
          getItem: async (key) => stored.get(key) ?? null,
          setItem: async (key, value) => void stored.set(key, value),
        },
      },
    );
    session.doctorLoading.set(false);
    session.status.set("open");
    session.localClient.set(local.client);
    session.clientRef.set(local.client);

    void (async () => {
      await pause();
      session.activateDevice(LOCAL_DEVICE);
      session.devices.syncWatchers();
      session.refreshProjects();
      await pause();
      session.screen.set("projects");
      ready.set(true);
    })();

    return (
      <View class="flex-1 bg-background">
        <View class="flex-row items-center gap-2 px-2 py-1">
          <Text testID="badge">{`badge ${badge()}`}</Text>
          <Text testID="asked">{`asked ${asked()}`}</Text>
          <Button
            label="Ask more"
            size="sm"
            testID="ask-more"
            onPress={() => {
              questions.local = [...questions.local, question("q-2", LOCAL_PROJECT.id, "And TLS?", 4_000)];
              local.push({ type: "question_changed", question: questions.local[1] });
            }}
          />
          <Button
            label="Open desk"
            size="sm"
            testID="open-desk"
            onPress={() => session.openProject(LOCAL_PROJECT)}
          />
          <Button
            label="Lose"
            size="sm"
            testID="lose-device"
            onPress={() =>
              sidecar.emit({ type: "device_status_changed", device: VPS.id, status: { state: "connecting" } })
            }
          />
          <Button
            label="Back"
            size="sm"
            testID="back-device"
            onPress={() =>
              sidecar.emit({
                type: "device_status_changed",
                device: VPS.id,
                status: { state: "online", path: "ssh", rtt_ms: 38 },
              })
            }
          />
          <Button
            label="Remove"
            size="sm"
            testID="remove-device"
            onPress={() => {
              void deviceOps(sidecar).remove(VPS.id, false).then(session.refreshProjects);
            }}
          />
        </View>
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
