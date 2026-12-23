import type { AttachmentDto, PreviewServerDto } from "../../generated";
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
};

/** `localhost:<port>` here; `<device>:<port> · not forwarded` on a remote device. */
export function addressLine(
  server: PreviewServerDto,
  ctx: AddressContext,
): string {
  if (!ctx.remote) {
    return `localhost:${server.port}`;
  }
  return `${ctx.deviceName ?? "remote device"}:${server.port} · not forwarded`;
}

/** The text that "Copy address" puts on the clipboard. */
export function copyableAddress(
  server: PreviewServerDto,
  ctx: AddressContext,
): string {
  return ctx.remote
    ? `${ctx.deviceName ?? "remote device"}:${server.port}`
    : `http://localhost:${server.port}`;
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
