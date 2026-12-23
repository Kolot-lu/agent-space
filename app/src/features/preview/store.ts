import { signal } from "nsh";
import {
  capturePreviewScreenshot,
  errorMessage,
  listPreviewScreenshots,
  listPreviewServers,
  onPreviewServersChanged,
  watchPreview,
  type DaemonClient,
} from "../../api";
import type {
  AgentId,
  AttachmentDto,
  PreviewServerDto,
} from "../../generated";

/** How many screenshots the gallery asks for. */
export const GALLERY_LIMIT = 10;

/**
 * Servers and screenshots of the agent whose Preview tab is open.
 *
 * `show(agent)` loads both lists and starts watching; `hide()` (or showing another agent)
 * stops the watch. Events of other agents are ignored.
 */
export function createPreviewStore(client: DaemonClient) {
  const servers = signal<readonly PreviewServerDto[]>([]);
  const shots = signal<readonly AttachmentDto[]>([]);
  const loading = signal(false);
  const error = signal<string | null>(null);
  /** Port being shot right now. */
  const capturing = signal<number | null>(null);
  /** Daemon message of the last failed shot, by port. */
  const captureErrors = signal<Readonly<Record<number, string>>>({});
  let current: AgentId | null = null;
  let generation = 0;
  let unsubscribe: (() => void) | null = null;

  function setCaptureError(port: number, message: string | null): void {
    const { [port]: _old, ...rest } = captureErrors();
    captureErrors.set(message == null ? rest : { ...rest, [port]: message });
  }

  async function loadShots(agent: AgentId, token: number): Promise<void> {
    const list = await listPreviewScreenshots(client, agent, GALLERY_LIMIT);
    if (token === generation) {
      shots.set(list);
    }
  }

  async function load(agent: AgentId, token: number): Promise<void> {
    loading.set(true);
    error.set(null);
    try {
      const list = await listPreviewServers(client, agent);
      if (token !== generation) {
        return;
      }
      servers.set(list);
      await watchPreview(client, agent, true);
      await loadShots(agent, token);
    } catch (err) {
      if (token === generation) {
        error.set(errorMessage(err));
      }
    } finally {
      if (token === generation) {
        loading.set(false);
      }
    }
  }

  function stopWatching(): void {
    unsubscribe?.();
    unsubscribe = null;
    if (current != null) {
      void watchPreview(client, current, false).catch(() => undefined);
    }
    current = null;
  }

  /** Opens the tab for `agent`: lists, watches, applies events. */
  async function show(agent: AgentId): Promise<void> {
    if (current === agent) {
      return;
    }
    stopWatching();
    generation += 1;
    current = agent;
    servers.set([]);
    shots.set([]);
    captureErrors.set({});
    capturing.set(null);
    unsubscribe = onPreviewServersChanged(client, (changed, list) => {
      if (changed === current) {
        servers.set(list);
      }
    });
    await load(agent, generation);
  }

  /** Closes the tab: stops the watch and ignores late answers. */
  function hide(): void {
    generation += 1;
    stopWatching();
    loading.set(false);
  }

  /** Reloads after a load error. */
  async function retry(): Promise<void> {
    if (current != null) {
      generation += 1;
      await load(current, generation);
    }
  }

  /** Takes a screenshot of `port`; the new shot goes first in the gallery. */
  async function capture(port: number): Promise<void> {
    const agent = current;
    if (agent == null || capturing() != null) {
      return;
    }
    const token = generation;
    capturing.set(port);
    setCaptureError(port, null);
    try {
      const shot = await capturePreviewScreenshot(client, agent, port);
      if (token !== generation) {
        return;
      }
      shots.set([shot, ...shots().filter((s) => s.id !== shot.id)]);
      await loadShots(agent, token).catch(() => undefined);
    } catch (err) {
      if (token === generation) {
        setCaptureError(port, errorMessage(err));
      }
    } finally {
      if (token === generation) {
        capturing.set(null);
      }
    }
  }

  return {
    servers,
    shots,
    loading,
    error,
    capturing,
    captureErrors,
    show,
    hide,
    retry,
    capture,
  };
}

export type PreviewStore = ReturnType<typeof createPreviewStore>;
