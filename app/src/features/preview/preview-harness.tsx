import process from "process";
import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, CommandOutput, Outcome } from "../../generated";
import { createFakeSidecar, forwardOps } from "../../api";
import { createFakeDevice } from "../../shell/devices/fake-device";
import { SAMPLE_AGENTS } from "../workspace/sample-agents";
import { AgentDetail } from "../workspace/agent-detail";
import { THREE_SERVERS, THREE_SHOTS, PREVIEW_AGENT, REMOTE_DEVICE, forward, server, shot } from "./fixtures";
import { MOCK_ERROR_PAGE_PNG, MOCK_PAGE_PNG } from "./shot-images";

/** What the fake daemon and device show. */
export type PreviewMode =
  | "three"
  | "empty"
  | "capture-error"
  | "remote"
  | "remote-forwarded"
  | "remote-opening"
  | "remote-error"
  | "remote-view-only"
  | "view-only"
  | "load-error"
  | "details";

const NO_BROWSER =
  "No Chrome, Chromium or Edge found on this computer. Install one or set Preview → Browser path.";

const isRemote = (mode: PreviewMode): boolean => mode.startsWith("remote");

function startingForwards(mode: PreviewMode) {
  switch (mode) {
    case "remote-forwarded":
      return [forward({ remote_port: 5173 }), forward({ remote_port: 8080 })];
    case "remote-opening":
      return [forward({ remote_port: 5173, state: "opening" })];
    default:
      return [];
  }
}

const DATABASE = server({ port: 5432, kind: "database", label: "Postgres", command: "postgres", pid: 103 });

function serversFor(mode: PreviewMode) {
  if (mode === "empty") {
    return [];
  }
  const all = mode === "remote" ? [...THREE_SERVERS, DATABASE] : THREE_SERVERS;
  return all.map((s) => ({ ...s }));
}

function answer(mode: PreviewMode, command: Command, captured: boolean): CommandOutput {
  switch (command.type) {
    case "list_preview_servers":
      return {
        type: "preview_servers",
        servers: serversFor(mode),
      };
    case "list_preview_screenshots":
      return {
        type: "attachments",
        attachments: shotsFor(mode, captured),
      };
    case "get_attachment_content":
      return {
        type: "attachment_content",
        mime: "image/png",
        data_base64: command.id === "s2" ? MOCK_ERROR_PAGE_PNG : MOCK_PAGE_PNG,
      };
    case "capture_preview_screenshot":
      return { type: "attachment", attachment: shot("new", 9000, 0) };
    case "tail_events":
      return { type: "agent_events", events: [] };
    default:
      return { type: "done" };
  }
}

function shotsFor(mode: PreviewMode, captured: boolean) {
  if (mode === "empty") {
    return [];
  }
  const fresh = captured ? [shot("new", 9000, 0)] : [];
  return [...fresh, ...THREE_SHOTS.map((s) => ({ ...s }))];
}

/**
 * The real agent view with its Details / Preview column on a fake daemon.
 * A log of commands, opened URLs and copied text is printed under the view
 * (except in `details` mode, which is only for screenshots).
 */
export function mountPreviewHarness(mode: PreviewMode, initialTab: "details" | "preview" = "preview"): void {
  function Harness() {
    const log = signal("");
    const note = (line: string) => log.set(`${untracked(log)}${line}\n`);
    let captured = false;
    const device = createFakeDevice({
      device: isRemote(mode) ? REMOTE_DEVICE : undefined,
      answer: (command) => {
        note(JSON.stringify(command));
        captured = captured || command.type === "capture_preview_screenshot";
        return answer(mode, command, captured);
      },
    });
    const real = device.client.request.bind(device.client);
    device.client.request = (command: Command): Promise<Outcome> => {
      if (mode === "capture-error" && command.type === "capture_preview_screenshot") {
        note(JSON.stringify(command));
        return Promise.resolve({ status: "failure", error: { code: "bad_request", message: NO_BROWSER } });
      }
      if (mode === "load-error" && command.type === "list_preview_servers") {
        return Promise.resolve({ status: "failure", error: { code: "internal", message: "daemon busy" } });
      }
      return real(command);
    };
    const sidecar = createFakeSidecar({
      forwards: startingForwards(mode),
      forwardError: mode === "remote-error" ? "this connection cannot forward ports" : undefined,
      onRequest: (request) => note(JSON.stringify(request)),
    });
    device.client.start();
    const ready = signal(false);
    setTimeout(() => {
      device.welcome();
      setTimeout(() => ready.set(true), 10);
    }, 0);
    const agent = { ...SAMPLE_AGENTS[0]!, id: PREVIEW_AGENT, status: { type: "running" as const } };
    return (
      <View class="flex-1 bg-background">
        <If when={ready()}>
        <AgentDetail
          agent={agent}
          client={device.client}
          providers={[]}
          side={{
            initialTab: mode === "details" ? "details" : initialTab,
            deviceName: isRemote(mode) ? "vps-hetzner" : undefined,
            viewOnly: mode === "view-only" || mode === "remote-view-only",
            forwards: isRemote(mode) ? forwardOps(sidecar) : undefined,
            onOpenUrl: (url) => note(`open ${url}`),
            onCopyText: (text) => note(`copy ${text}`),
          }}
        />
        </If>
        <If when={mode !== "details" && (process.env.KAS_SCREENSHOT_DIR ?? "") === ""}>
          <Text testID="preview-harness-log" class="px-2 py-1 text-[11px] text-muted-foreground">
            {log()}
          </Text>
        </If>
      </View>
    );
  }
  mount(() => (
    <Window id="main" title="Preview">
      <Harness />
    </Window>
  ));
}
