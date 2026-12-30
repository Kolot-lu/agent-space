import { expect, open, test } from "nsh/test";

async function openPanel(entry: string) {
  const app = await open(entry, { platform: "macos", width: 1440, height: 900 });
  await app.waitFor("id:agent-side-panel");
  return app;
}

const logOf = (app: { texts: () => string[] }): string =>
  app.texts().filter((t) => t.includes("{") || t.includes("open ") || t.includes("copy ")).join("\n");

const has = (app: { texts: () => string[] }, part: string): boolean =>
  app.texts().some((t) => t.includes(part));

test("three servers: Up, shared, Stopped, with thumbnails", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-server-5173");
  expect(app.shows("id:preview-server-8080-shared")).toBe(true);
  expect(app.shows("id:preview-server-5173-shared")).toBe(false);
  expect(has(app, "localhost:5173")).toBe(true);
  expect(has(app, "last run 11:20")).toBe(true);
  expect(app.shows("id:preview-server-6006-open")).toBe(false);
  expect(app.shows("id:preview-server-6006-shot")).toBe(false);
  expect(app.shows("id:preview-server-5173-open")).toBe(true);
  await app.waitFor("id:preview-shot-s1");
  expect(app.shows("id:preview-shot-s3")).toBe(true);
});

test("Up servers come first, then by port", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-server-6006");
  const labels = app
    .texts()
    .filter((t) => ["frontend dev server", "backend API", "Storybook"].includes(t));
  expect(labels).toEqual(["frontend dev server", "backend API", "Storybook"]);
});

test("Open and Copy address use the local address", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-server-5173-open");
  await app.press("id:preview-server-5173-open");
  await app.press("id:preview-server-5173-copy");
  await app.waitUntil(() => logOf(app).includes("copy http://localhost:5173"));
  expect(logOf(app)).toContain("open http://localhost:5173");
});

test("empty state, and no gallery header", async () => {
  const app = await openPanel("./harness-empty.tsx");
  await app.waitFor("id:preview-empty");
  expect(has(app, "No servers yet. When this agent starts a dev server, it shows up here.")).toBe(true);
  expect(has(app, "Latest screenshots")).toBe(false);
});

test("a load error shows one line and Retry", async () => {
  const app = await openPanel("./harness-load-error.tsx");
  await app.waitFor("id:preview-error");
  expect(has(app, "daemon busy")).toBe(true);
  expect(app.shows("id:preview-retry")).toBe(true);
});

test("capture adds the new thumbnail first", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-server-5173-shot");
  await app.press("id:preview-server-5173-shot");
  await app.waitFor("id:preview-shot-new");
  expect(logOf(app)).toContain('"type":"capture_preview_screenshot"');
  const captions = app.texts().filter((t) => t.startsWith(":"));
  expect(captions.length).toBe(4);
  expect(captions[0]?.startsWith(":9000")).toBe(true);
});

test("a thumbnail opens the lightbox", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-shot-s1");
  await app.waitUntil(() => true);
  await app.press("id:preview-shot-s1");
  await app.waitFor("id:preview-lightbox");
  expect(has(app, "preview-5173-20261223-000000.png")).toBe(true);
});

test("a capture error shows the daemon text on the row", async () => {
  const app = await openPanel("./harness-capture-error.tsx");
  await app.waitFor("id:preview-server-5173-shot");
  await app.press("id:preview-server-5173-shot");
  await app.waitFor("id:preview-server-5173-error");
  expect(has(app, "No Chrome, Chromium or Edge found on this computer.")).toBe(true);
});

test("a remote device shows its name, no forwarding yet, and no Open", async () => {
  const app = await openPanel("./harness-remote.tsx");
  await app.waitFor("id:preview-server-5173");
  expect(has(app, "vps-hetzner:5173 · not forwarded")).toBe(true);
  expect(app.shows("id:preview-server-5173-open")).toBe(false);
  expect(app.shows("id:preview-server-5173-copy")).toBe(true);
});

test("a view-only device cannot take screenshots", async () => {
  const app = await openPanel("./harness-view-only.tsx");
  await app.waitFor("id:preview-server-5173-shot");
  await expect(app.press("id:preview-server-5173-shot")).rejects.toMatchObject({
    code: "ERR_NSH_TEST_DISABLED",
  });
  expect(logOf(app)).not.toContain("capture_preview_screenshot");
});

test("the column watches the daemon while it is open, so the Preview count stays current", async () => {
  const app = await openPanel("./harness-three.tsx");
  await app.waitFor("id:preview-server-5173");
  expect(logOf(app)).toContain('"type":"watch_preview"');
  expect(logOf(app)).toContain('"on":true');
  await app.press("id:agent-side-tabs-details");
  await app.waitFor("id:agent-details");
  expect(logOf(app)).not.toContain('"on":false');
  expect(app.shows("id:agent-side-tabs-preview-badge")).toBe(true);
  expect(app.shows("id:preview-panel")).toBe(false);
  expect(app.shows("id:agent-details")).toBe(true);
});

test("a remote server offers Forward; it opens and shows the forwarded address", async () => {
  const app = await openPanel("./harness-remote.tsx");
  await app.waitFor("id:preview-server-5173-forward");
  expect(app.shows("id:preview-server-5173-open")).toBe(false);
  expect(has(app, "vps-hetzner:5173 · not forwarded")).toBe(true);
  await app.press("id:preview-server-5173-forward");
  await app.waitFor("id:preview-server-5173-stop-forward");
  expect(has(app, "vps-hetzner:5173 → forwarded to localhost:5173")).toBe(true);
  expect(logOf(app)).toContain('"type":"open_forward"');
  expect(app.shows("id:preview-server-5173-forward")).toBe(false);
  await app.press("id:preview-server-5173-open");
  await app.press("id:preview-server-5173-copy");
  await app.waitUntil(() => logOf(app).includes("copy localhost:5173"));
  expect(logOf(app)).toContain("open http://localhost:5173");
});

test("forwards that exist show when the tab opens; Stop forwarding ends one", async () => {
  const app = await openPanel("./harness-remote-forwarded.tsx");
  await app.waitFor("id:preview-server-5173-stop-forward");
  expect(has(app, "vps-hetzner:8080 → forwarded to localhost:8080")).toBe(true);
  await app.press("id:preview-server-5173-stop-forward");
  await app.waitFor("id:preview-server-5173-forward");
  expect(has(app, "vps-hetzner:5173 · not forwarded")).toBe(true);
  expect(has(app, "vps-hetzner:8080 → forwarded to localhost:8080")).toBe(true);
  expect(logOf(app)).toContain('"type":"close_forward"');
});

test("a forward that is opening says so", async () => {
  const app = await openPanel("./harness-remote-opening.tsx");
  await app.waitFor("id:preview-server-5173-stop-forward");
  expect(has(app, "vps-hetzner:5173 · forwarding…")).toBe(true);
});

test("a refused forward shows the sidecar message on the row", async () => {
  const app = await openPanel("./harness-remote-error.tsx");
  await app.waitFor("id:preview-server-5173-forward");
  await app.press("id:preview-server-5173-forward");
  await app.waitFor("id:preview-server-5173-forward-error");
  expect(has(app, "this connection cannot forward ports")).toBe(true);
  expect(app.shows("id:preview-server-5173-forward")).toBe(true);
});

test("a view-only device cannot forward", async () => {
  const app = await openPanel("./harness-remote-view-only.tsx");
  await app.waitFor("id:preview-server-5173-forward");
  await expect(app.press("id:preview-server-5173-forward")).rejects.toMatchObject({
    code: "ERR_NSH_TEST_DISABLED",
  });
  expect(logOf(app)).not.toContain("open_forward");
});

test("databases never forward; this device has no forward controls", async () => {
  const remote = await openPanel("./harness-remote.tsx");
  await remote.waitFor("id:preview-server-5432");
  expect(remote.shows("id:preview-server-5432-forward")).toBe(false);
  expect(remote.shows("id:preview-server-5432-copy")).toBe(true);
  expect(remote.shows("id:preview-server-6006-forward")).toBe(false);
  expect(remote.shows("id:preview-server-5173-forward")).toBe(true);
  const local = await openPanel("./harness-three.tsx");
  await local.waitFor("id:preview-server-5173");
  expect(local.shows("id:preview-server-5173-forward")).toBe(false);
  expect(has(local, "localhost:5173")).toBe(true);
});

test("a stopped server names the host it ran on", async () => {
  const remote = await openPanel("./harness-remote.tsx");
  await remote.waitFor("id:preview-server-6006");
  expect(has(remote, "vps-hetzner:6006 · last run 11:20")).toBe(true);
  const local = await openPanel("./harness-three.tsx");
  await local.waitFor("id:preview-server-6006");
  expect(has(local, "localhost:6006 · last run 11:20")).toBe(true);
});

test("the Preview switch shows how many servers are up while Details is open", async () => {
  const app = await openPanel("./harness-details.tsx");
  await app.waitFor("id:agent-side-tabs-preview-badge");
  expect(app.texts().map(String)).toContain("2");
  expect(app.shows("id:agent-details")).toBe(true);
});

test("no badge when no server is up", async () => {
  const app = await openPanel("./harness-empty.tsx");
  await app.waitFor("id:preview-empty");
  expect(app.shows("id:agent-side-tabs-preview-badge")).toBe(false);
});
