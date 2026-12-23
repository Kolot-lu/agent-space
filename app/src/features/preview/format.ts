import type { AttachmentDto, ForwardRecord, PreviewServerDto } from "../../generated";
import { formatClockHm } from "../../ui";

/** Up servers first, then by port. Does not change the input. */
export function sortServers(
  servers: readonly PreviewServerDto[],
): PreviewServerDto[] {
  return [...servers].sort((a, b) => {
    if (a.state !== b.state) {
      return a.state === "up" ? -1 : 1;
    }
    return a.port - b.port;
  });
}

/** Where to reach a server from this laptop, or which device holds it. */
export type AddressContext = {
  readonly remote: boolean;
  /** Name of the remote device; used only when `remote`. */
  readonly deviceName?: string;
  /** This server's forward on this laptop, if the sidecar knows one. */
  readonly forward?: ForwardRecord;
};

/**
 * `localhost:<port>` here. On a remote device: `<device>:<port> → forwarded to localhost:<local>`,
 * `… · forwarding…`, the forward's error, or `… · not forwarded`.
 */
export function addressLine(
  server: PreviewServerDto,
  ctx: AddressContext,
): string {
  if (!ctx.remote) {
    return `localhost:${server.port}`;
  }
  const remote = `${ctx.deviceName ?? "remote device"}:${server.port}`;
  const forward = ctx.forward;
  if (forward?.error != null && forward.error !== "") {
    return forward.error;
  }
  switch (forward?.state) {
    case "open":
      return `${remote} → forwarded to localhost:${forward.local_port}`;
    case "opening":
      return `${remote} · forwarding…`;
    default:
      return `${remote} · not forwarded`;
  }
}

/** `localhost:<port>` here, `<device>:<port>` on a remote device (no forward state). */
export function hostPort(server: PreviewServerDto, ctx: AddressContext): string {
  return ctx.remote
    ? `${ctx.deviceName ?? "remote device"}:${server.port}`
    : `localhost:${server.port}`;
}

/** True when the forward's own error replaces the address line. */
export function hasForwardError(ctx: AddressContext): boolean {
  return ctx.remote && ctx.forward?.error != null && ctx.forward.error !== "";
}

/** The text that "Copy address" puts on the clipboard. */
export function copyableAddress(
  server: PreviewServerDto,
  ctx: AddressContext,
): string {
  if (!ctx.remote) {
    return `http://localhost:${server.port}`;
  }
  return ctx.forward?.state === "open"
    ? `localhost:${ctx.forward.local_port}`
    : `${ctx.deviceName ?? "remote device"}:${server.port}`;
}

/** `last run HH:MM` for a stopped server. */
export function lastRunLabel(server: PreviewServerDto): string {
  return `last run ${formatClockHm(server.last_seen)}`;
}

/** Databases have no page to open or shoot. */
export function isPageServer(server: PreviewServerDto): boolean {
  return server.kind !== "database";
}

const SHOT_NAME = /^preview-(\d+)-/;

/** `:<port> · HH:MM` caption for a screenshot (the name carries the port, not the page path). */
export function shotCaption(shot: AttachmentDto): string {
  const port = SHOT_NAME.exec(shot.name)?.[1];
  const at = formatClockHm(shot.created_at);
  return port == null ? at : `:${port} · ${at}`;
}
