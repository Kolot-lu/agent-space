type FakeEvent = { data?: unknown; code?: number; reason?: string; message?: string };

type Listener = (event?: FakeEvent) => void;

/**
 * Minimal in-memory WebSocket stand-in for unit tests (no real network).
 */
export class FakeWebSocket {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSING = 2;
  static readonly CLOSED = 3;

  readyState = FakeWebSocket.CONNECTING;
  readonly sent: string[] = [];
  private readonly listeners = new Map<string, Set<Listener>>();
  private autoOpen: boolean;

  constructor(options?: { autoOpen?: boolean }) {
    this.autoOpen = options?.autoOpen ?? true;
    if (this.autoOpen) {
      Promise.resolve().then(() => this.simulateOpen());
    }
  }

  addEventListener(type: string, listener: Listener): void {
    let set = this.listeners.get(type);
    if (!set) {
      set = new Set();
      this.listeners.set(type, set);
    }
    set.add(listener);
  }

  removeEventListener(type: string, listener: Listener): void {
    this.listeners.get(type)?.delete(listener);
  }

  send(data: string): void {
    if (this.readyState !== FakeWebSocket.OPEN) {
      throw new Error("FakeWebSocket is not open");
    }
    this.sent.push(data);
  }

  close(): void {
    if (this.readyState === FakeWebSocket.CLOSED) {
      return;
    }
    this.readyState = FakeWebSocket.CLOSED;
    this.emit("close");
  }

  simulateOpen(): void {
    this.readyState = FakeWebSocket.OPEN;
    this.emit("open");
  }

  simulateMessage(data: string): void {
    this.emit("message", { data });
  }

  simulateError(): void {
    this.emit("error");
  }

  /** The connection ends from the other side, as a broken or refused frame ends it. */
  simulateDrop(code: number, reason: string, message: string): void {
    this.readyState = FakeWebSocket.CLOSED;
    this.emit("error", { message });
    this.emit("close", { code, reason });
  }

  private emit(type: string, event?: FakeEvent): void {
    const set = this.listeners.get(type);
    if (!set) {
      return;
    }
    for (const listener of [...set]) {
      listener(event);
    }
  }
}
