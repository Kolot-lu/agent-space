import { createDaemonClient, type DaemonClient, type DaemonError } from "../../api";
import { PROTOCOL_VERSION, deviceUiUrl } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type { Command, CommandOutput, Outcome } from "../../generated";

export type FakeDeviceOptions = {
  /** Remote device id; omit for a client of this device. */
  readonly device?: string;
  readonly version?: string;
  readonly answer: (command: Command) => CommandOutput;
  /** A message here makes the daemon refuse the command with it. */
  readonly refuse?: (command: Command) => string | null;
  readonly onWelcome?: (info: { daemonVersion: string }) => void;
  readonly onOutcome?: (outcome: Outcome) => void;
  readonly onError?: (error: DaemonError) => void;
};

export type FakeDevice = {
  readonly client: DaemonClient;
  /** Commands the client sent, in order. */
  readonly sent: () => Command[];
  /** Completes the handshake of the newest socket. */
  readonly welcome: () => void;
  /** The daemon rejects the hello for a protocol mismatch and keeps the socket open. */
  readonly mismatch: () => void;
  /** Closes the newest socket; the client reconnects on its own. */
  readonly drop: () => void;
  /** Pushes an event as the daemon. */
  readonly push: (event: unknown) => void;
};

/** A `DaemonClient` on fake sockets whose daemon answers requests from `answer`. */
export function createFakeDevice(options: FakeDeviceOptions): FakeDevice {
  const sockets: FakeWebSocket[] = [];
  const sent: Command[] = [];
  const createSocket = (): WebSocket => {
    const socket = new FakeWebSocket({ autoOpen: true });
    const send = socket.send.bind(socket);
    socket.send = (data: string): void => {
      send(data);
      const frame = JSON.parse(data) as { type: string; id?: number; command?: Command };
      if (frame.type === "request" && frame.command != null) {
        sent.push(frame.command);
        const refusal = options.refuse?.(frame.command) ?? null;
        const outcome: Outcome =
          refusal == null
            ? { status: "success", output: options.answer(frame.command) }
            : { status: "failure", error: { code: "bad_request", message: refusal } };
        queueMicrotask(() =>
          socket.simulateMessage(JSON.stringify({ type: "response", id: frame.id, outcome })),
        );
      }
    };
    sockets.push(socket);
    return socket as unknown as WebSocket;
  };
  const client = createDaemonClient({
    token: "test-token",
    device: options.device,
    url: options.device == null ? undefined : deviceUiUrl(options.device),
    createSocket,
    onOutcome: options.onOutcome,
    onError: options.onError,
    onWelcome: (info) => options.onWelcome?.({ daemonVersion: info.daemonVersion }),
  });
  const newest = (): FakeWebSocket => sockets[sockets.length - 1]!;
  return {
    client,
    sent: () => sent,
    welcome: () =>
      newest().simulateMessage(
        JSON.stringify({
          type: "welcome",
          protocol_version: PROTOCOL_VERSION,
          daemon_version: options.version ?? "1.0.0",
        }),
      ),
    mismatch: () =>
      newest().simulateMessage(
        JSON.stringify({ type: "rejected", error: { code: "version_mismatch", message: "protocol differs" } }),
      ),
    drop: () => newest().close(),
    push: (event) => newest().simulateMessage(JSON.stringify({ type: "event", event })),
  };
}
