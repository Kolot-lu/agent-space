import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { MCP_JSON_SECRET } from "./mcp-fixtures";

async function openSettings() {
  const app = await open("./mcp-harness-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:mcp-servers-screen");
  await app.waitFor("id:mcp-row-kas");
  return app;
}

function commandLog(app: { texts: () => unknown[] }): string {
  const texts = appTexts(app);
  const start = texts.findIndex((text) => text.includes("no-command") || text.includes("{"));
  return texts.slice(Math.max(start, 0)).join("\n");
}

function productTexts(app: { texts: () => unknown[] }): string {
  return appTexts(app)
    .filter((text) => text !== "no-command" && !text.includes('"type":'))
    .join("\n");
}

test("table renders built-in, stored and repo rows", async () => {
  const app = await openSettings();
  expect(app.shows("id:mcp-row-kas")).toBe(true);
  expect(app.shows("id:mcp-row-kas-builtin")).toBe(true);
  expect(app.shows("id:mcp-row-postgres")).toBe(true);
  expect(app.shows("id:mcp-row-github")).toBe(true);
  expect(app.shows("id:mcp-row-sentry")).toBe(true);
  expect(app.shows("id:mcp-row-sentry-repo")).toBe(true);
  expect(appTexts(app).some((text) => text.includes("Required"))).toBe(true);
  expect(appTexts(app).some((text) => text.includes("Off · secret needed"))).toBe(
    true,
  );
  expect(app.shows("id:mcp-row-github-missing-secret")).toBe(true);
  expect(
    appTexts(app).some((text) =>
      text.includes("GITHUB_GITHUB_PERSONAL_ACCESS_TOKEN"),
    ),
  ).toBe(true);
});

test("missing secret link opens Secrets", async () => {
  const app = await openSettings();
  await app.press("id:mcp-row-github-secrets");
  await app.waitFor("id:mcp-secrets-opened");
});

test("switch calls setMcpServerEnabled", async () => {
  const app = await openSettings();
  await app.press("id:mcp-row-postgres-enabled");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"set_mcp_server_enabled"'),
  );
  expect(commandLog(app)).toContain('"id":"postgres"');
});

test("role edit calls updateMcpServer", async () => {
  const app = await openSettings();
  await app.press("id:mcp-roles-postgres-frontend");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"update_mcp_server"'),
  );
  expect(commandLog(app)).toContain('"id":"postgres"');
});

test("remove asks to confirm", async () => {
  const app = await openSettings();
  await app.press("id:mcp-row-postgres-remove");
  await app.waitFor("id:mcp-remove-dialog");
  expect(commandLog(app).includes('"type":"remove_mcp_server"')).toBe(false);
  await app.press("id:mcp-remove-confirm");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"remove_mcp_server"'),
  );
});

test("catalog add with a required env sends the value once and shows Added", async () => {
  const app = await openSettings();
  await app.press("id:mcp-catalog-figma-add");
  await app.waitFor("id:mcp-catalog-figma-env-FIGMA_API_KEY");
  await app.type("id:mcp-catalog-figma-env-FIGMA_API_KEY", "figd_catalog_secret_value");
  await app.press("id:mcp-catalog-figma-confirm");
  await app.waitFor("id:mcp-catalog-figma-added");
  const log = commandLog(app);
  expect(log).toContain('"type":"add_mcp_server"');
  expect(log.split('"type":"add_mcp_server"').length - 1).toBe(1);
  expect(productTexts(app).includes("figd_catalog_secret_value")).toBe(false);
});

test("paste JSON shows the moved key names without values", async () => {
  const app = await openSettings();
  await app.press("id:mcp-add-tabs-json");
  await app.waitFor("id:mcp-json-input");
  await app.type(
    "id:mcp-json-input",
    `{"mcpServers":{"vaulted":{"command":"npx","env":{"SENTRY_AUTH_TOKEN":"${MCP_JSON_SECRET}"}}}}`,
  );
  await app.press("id:mcp-json-add");
  await app.waitFor("id:mcp-json-moved");
  const texts = productTexts(app);
  expect(texts).toContain("Moved to the vault: SENTRY_AUTH_TOKEN");
  expect(texts.includes(MCP_JSON_SECRET)).toBe(false);
});

test("pending request banner Approve and Reject call the changeset client", async () => {
  const app = await openSettings();
  await app.waitFor("id:mcp-request-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa97-approve");
  await app.press("id:mcp-request-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa97-approve");
  await app.waitUntil(() => commandLog(app).includes('"type":"approve_change"'));
  expect(commandLog(app)).toContain("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa97");
});

test("pending request banner Reject calls rejectChange", async () => {
  const app = await openSettings();
  await app.press("id:mcp-request-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa97-reject");
  await app.waitUntil(() => commandLog(app).includes('"type":"reject_change"'));
});

test("tooling_changed reloads the table", async () => {
  const app = await openSettings();
  expect(app.shows("id:mcp-row-added-live")).toBe(false);
  await app.press("id:mcp-harness-reload");
  await app.waitFor("id:mcp-row-added-live");
});

test("nav shows the MCP servers section", async () => {
  const app = await openSettings();
  expect(app.shows("id:project-settings-nav-mcp")).toBe(true);
  await app.waitFor("id:mcp-servers-screen");
});
