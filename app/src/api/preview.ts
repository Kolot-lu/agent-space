import type {
  AgentId,
  AttachmentDto,
  Event,
  PreviewServerDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Options for one screenshot; the daemon applies its defaults for what is left out. */
export type CaptureOptions = {
  readonly path?: string;
  readonly width?: number;
  readonly height?: number;
  readonly waitMs?: number;
};

/** Servers detected for an agent, stopped ones included (`list_preview_servers`). */
export async function listPreviewServers(
  client: DaemonClient,
  agent: AgentId,
): Promise<PreviewServerDto[]> {
  const outcome = await client.request({ type: "list_preview_servers", agent });
  return expectOutput(outcome, "preview_servers", "list_preview_servers").servers;
}

/** Starts or stops live updates of one agent's servers for this client (`watch_preview`). */
export async function watchPreview(
  client: DaemonClient,
  agent: AgentId,
  on: boolean,
): Promise<void> {
  const outcome = await client.request({ type: "watch_preview", agent, on });
  expectOutput(outcome, "done", "watch_preview");
}

/** Takes a screenshot of a live server and returns the saved attachment (`capture_preview_screenshot`). */
export async function capturePreviewScreenshot(
  client: DaemonClient,
  agent: AgentId,
  port: number,
  options: CaptureOptions = {},
): Promise<AttachmentDto> {
  const outcome = await client.request({
    type: "capture_preview_screenshot",
    agent,
    port,
    ...(options.path != null ? { path: options.path } : {}),
    ...(options.width != null ? { width: options.width } : {}),
    ...(options.height != null ? { height: options.height } : {}),
    ...(options.waitMs != null ? { wait_ms: options.waitMs } : {}),
  });
  return expectOutput(outcome, "attachment", "capture_preview_screenshot").attachment;
}

/** Latest screenshots of an agent's servers, newest first (`list_preview_screenshots`). */
export async function listPreviewScreenshots(
  client: DaemonClient,
  agent: AgentId,
  limit: number,
): Promise<AttachmentDto[]> {
  const outcome = await client.request({ type: "list_preview_screenshots", agent, limit });
  return expectOutput(outcome, "attachments", "list_preview_screenshots").attachments;
}

/** The browser path override for screenshots, or `null` for the automatic lookup. */
export async function getPreviewSettings(client: DaemonClient): Promise<string | null> {
  const outcome = await client.request({ type: "get_preview_settings" });
  return expectOutput(outcome, "preview_settings", "get_preview_settings").browser_path ?? null;
}

/** Saves the browser path override; `null` or empty clears it (`set_preview_settings`). */
export async function setPreviewSettings(
  client: DaemonClient,
  browserPath: string | null,
): Promise<void> {
  const path = browserPath?.trim() ?? "";
  const outcome = await client.request({
    type: "set_preview_settings",
    ...(path !== "" ? { browser_path: path } : {}),
  });
  expectOutput(outcome, "preview_settings", "set_preview_settings");
}

/** Subscribes to `preview_servers_changed`. Returns an unsubscribe function. */
export function onPreviewServersChanged(
  client: DaemonClient,
  handler: (agent: AgentId, servers: PreviewServerDto[]) => void,
): () => void {
  return client.subscribe((event: Event) => {
    if (event.type === "preview_servers_changed") {
      handler(event.agent, event.servers);
    }
  });
}
