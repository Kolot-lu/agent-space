import type {
  ChangesetDto,
  McpCatalogEntryDto,
  McpServerViewDto,
  ModelSettings,
} from "../../generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

export const MCP_PROJECT = SAMPLE_WORKSPACE_PROJECT;
export const MCP_REQUEST_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa97";
export const MCP_JSON_SECRET = "abcdefghijklmnopqrstuv";

export const MCP_ROLES = ["coordinator", "backend", "frontend", "tests"] as const;

export function mcpModelSettings(): ModelSettings {
  const choice = { provider: "claude", model: "sonnet" };
  return {
    global: { coordinator: choice, worker: choice },
    roles: MCP_ROLES.map((role) => ({ role, model: choice })),
  };
}

export function mcpCatalog(): McpCatalogEntryDto[] {
  return [
    catalogStdio("github", "GitHub", "GitHub issues, pull requests and repository metadata.", [
      "GITHUB_PERSONAL_ACCESS_TOKEN",
    ]),
    catalogStdio("playwright", "Playwright", "Browser automation through Playwright.", []),
    catalogStdio("filesystem", "Filesystem", "Read and write files under the project root.", []),
    catalogStdio("shadcn", "shadcn", "shadcn/ui component registry helpers.", []),
    {
      id: "figma",
      name: "Figma",
      description: "Figma files and design tokens over HTTP.",
      transport: {
        type: "http",
        url: "https://mcp.figma.com/mcp",
        headers: [],
      },
      required_env: ["FIGMA_API_KEY"],
      roles_hint: { type: "all" },
    },
  ];
}

export function storedPostgres(): McpServerViewDto {
  return {
    id: "postgres",
    name: "postgres",
    transport: {
      type: "stdio",
      command: "npx",
      args: ["-y", "postgres-mcp"],
      env: [],
    },
    roles: { type: "roles", roles: ["coordinator", "backend"] },
    enabled: true,
    source: { type: "user" },
    missing_secret: false,
    missing_secret_name: undefined,
  };
}

export function storedGithubMissing(): McpServerViewDto {
  return {
    id: "github",
    name: "github",
    transport: {
      type: "stdio",
      command: "npx",
      args: ["-y", "@modelcontextprotocol/server-github"],
      env: [
        {
          name: "GITHUB_PERSONAL_ACCESS_TOKEN",
          secret_name: undefined,
        },
      ],
    },
    roles: { type: "all" },
    enabled: false,
    source: { type: "catalog", entry: "github" },
    missing_secret: true,
    missing_secret_name: "GITHUB_GITHUB_PERSONAL_ACCESS_TOKEN",
  };
}

export function repoSentry(): McpServerViewDto {
  return {
    id: "sentry",
    name: "sentry",
    transport: {
      type: "stdio",
      command: "npx",
      args: ["-y", "@sentry/mcp-server"],
      env: [],
    },
    roles: { type: "all" },
    enabled: true,
    source: { type: "repo", path: ".mcp.json" },
    missing_secret: false,
    missing_secret_name: undefined,
  };
}

export function pendingPlaywrightRequest(): ChangesetDto {
  return {
    id: MCP_REQUEST_ID,
    project: MCP_PROJECT.id,
    author: {
      type: "agent",
      agent: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    },
    reason: "run browser checks without starting a local server",
    created_at: 1_700_000_200_000,
    items: [
      {
        index: 0,
        kind: {
          type: "add_mcp_server",
          input: {
            name: "playwright",
            transport: {
              type: "stdio",
              command: "npx",
              args: ["-y", "@playwright/mcp@latest"],
              env: [],
            },
            roles: { type: "roles", roles: ["tests"] },
          },
        },
        status: "pending",
        error: null,
        has_undo: false,
      },
    ],
  };
}

function catalogStdio(
  id: string,
  name: string,
  description: string,
  required: string[],
): McpCatalogEntryDto {
  return {
    id,
    name,
    description,
    transport: { type: "stdio", command: "npx", args: ["-y", id], env: [] },
    required_env: required,
    roles_hint: { type: "all" },
  };
}
