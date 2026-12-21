/**
 * MCP settings shots. Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { MCP_JSON_SECRET } from "./mcp-fixtures";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of MCP servers in project settings", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await open("./mcp-harness-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await light.waitFor("id:mcp-row-kas");
  await light.waitFor("id:mcp-add-catalog");
  await light.screenshot(`${SCREENSHOT_DIR}/mcp-servers-light.png`);

  const dark = await open("./mcp-harness-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "dark",
  });
  await dark.waitFor("id:mcp-row-kas");
  await dark.screenshot(`${SCREENSHOT_DIR}/mcp-servers-dark.png`);

  const json = await open("./mcp-harness-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
    colorScheme: "light",
  });
  await json.waitFor("id:mcp-add-tabs");
  await json.press("id:mcp-add-tabs-json");
  await json.waitFor("id:mcp-json-input");
  await json.type(
    "id:mcp-json-input",
    `{"mcpServers":{"vaulted":{"command":"npx","env":{"SENTRY_AUTH_TOKEN":"${MCP_JSON_SECRET}"}}}}`,
  );
  await json.press("id:mcp-json-add");
  await json.waitFor("id:mcp-json-moved");
  expectMoved(json);
  await json.screenshot(`${SCREENSHOT_DIR}/mcp-json-moved-light.png`);
});

function expectMoved(app: { texts: () => unknown[] }): void {
  const texts = appTexts(app)
    .filter((text) => text !== "no-command" && !text.includes('"type":'))
    .join("\n");
  if (!texts.includes("SENTRY_AUTH_TOKEN") || texts.includes(MCP_JSON_SECRET)) {
    throw new Error("moved-key line missing or secret value rendered");
  }
}
