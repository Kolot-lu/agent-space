import type { AttachmentDto, ForwardRecord, PreviewServerDto } from "../../generated";

/** Agent used by preview tests and screenshots. */
export const PREVIEW_AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
/** A second agent, to prove events of other agents are ignored. */
export const OTHER_AGENT = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

/** 2026-12-23 11:20 local time, so "last run 11:20" is stable for the zone of the test run. */
export const LAST_RUN = new Date(2026, 11, 23, 11, 20).getTime();

/** A detected server with sensible defaults; override what the test cares about. */
export function server(over: Partial<PreviewServerDto>): PreviewServerDto {
  return {
    agent: PREVIEW_AGENT,
    port: 5173,
    bind: "loopback",
    kind: "frontend",
    label: "frontend dev server",
    command: "pnpm dev",
    pid: 100,
    state: "up",
    shared: false,
    since: LAST_RUN - 60_000,
    last_seen: LAST_RUN,
    ...over,
  };
}

/** Up, Up shared, Stopped (the design's three rows). */
export const THREE_SERVERS: readonly PreviewServerDto[] = [
  server({}),
  server({ port: 8080, kind: "backend", label: "backend API", command: "cargo run -p api", pid: 101, shared: true }),
  server({ port: 6006, kind: "static", label: "Storybook", command: "pnpm storybook", pid: 102, state: "stopped" }),
];

/** A saved screenshot attachment. */
export function shot(id: string, port: number, at: number): AttachmentDto {
  return {
    id,
    name: `preview-${port}-20261223-${String(at).padStart(6, "0")}.png`,
    mime: "image/png",
    kind: "image",
    size: 2048,
    created_at: new Date(2026, 11, 23, 14, 6).getTime() - at * 60_000,
  };
}

/** Three screenshots, newest first. */
export const THREE_SHOTS: readonly AttachmentDto[] = [
  shot("s1", 5173, 0),
  shot("s2", 5173, 1),
  shot("s3", 8080, 26),
];

/** Remote device used by the forwarding tests and screenshots. */
export const REMOTE_DEVICE = "dev-vps";

/** A forward of `port` on the remote device. */
export function forward(over: Partial<ForwardRecord> & { remote_port: number }): ForwardRecord {
  return { device: REMOTE_DEVICE, local_port: over.remote_port, state: "open", ...over };
}
