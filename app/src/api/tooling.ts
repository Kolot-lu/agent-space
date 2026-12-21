import type {
  McpCatalogEntryDto,
  McpJsonParseDto,
  McpServerViewDto,
  McpServerWriteDto,
  ProjectId,
  RoleFilterDto,
  SkillInputDto,
  SkillViewDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Lists project MCP servers, including repo-file servers (`list_mcp_servers`).
 */
export async function listMcpServers(
  client: DaemonClient,
  project: ProjectId,
): Promise<McpServerViewDto[]> {
  const outcome = await client.request({
    type: "list_mcp_servers",
    project,
  });
  return expectOutput(outcome, "mcp_servers", "list_mcp_servers").servers;
}

/**
 * Adds an MCP server. Secret-looking values move into the vault (`add_mcp_server`).
 */
export async function addMcpServer(
  client: DaemonClient,
  project: ProjectId,
  input: McpServerWriteDto,
): Promise<McpServerViewDto> {
  const outcome = await client.request({
    type: "add_mcp_server",
    project,
    input,
  });
  return expectOutput(outcome, "mcp_server", "add_mcp_server").server;
}

/**
 * Updates a stored MCP server (`update_mcp_server`).
 */
export async function updateMcpServer(
  client: DaemonClient,
  project: ProjectId,
  id: string,
  input: McpServerWriteDto,
): Promise<McpServerViewDto> {
  const outcome = await client.request({
    type: "update_mcp_server",
    project,
    id,
    input,
  });
  return expectOutput(outcome, "mcp_server", "update_mcp_server").server;
}

/**
 * Removes a stored MCP server (`remove_mcp_server`).
 */
export async function removeMcpServer(
  client: DaemonClient,
  project: ProjectId,
  id: string,
): Promise<void> {
  const outcome = await client.request({
    type: "remove_mcp_server",
    project,
    id,
  });
  expectOutput(outcome, "done", "remove_mcp_server");
}

/**
 * Enables or disables a stored MCP server (`set_mcp_server_enabled`).
 */
export async function setMcpServerEnabled(
  client: DaemonClient,
  project: ProjectId,
  id: string,
  enabled: boolean,
): Promise<McpServerViewDto> {
  const outcome = await client.request({
    type: "set_mcp_server_enabled",
    project,
    id,
    enabled,
  });
  return expectOutput(outcome, "mcp_server", "set_mcp_server_enabled").server;
}

/**
 * Built-in MCP catalog (`list_mcp_catalog`).
 */
export async function listMcpCatalog(
  client: DaemonClient,
): Promise<McpCatalogEntryDto[]> {
  const outcome = await client.request({ type: "list_mcp_catalog" });
  return expectOutput(outcome, "mcp_catalog", "list_mcp_catalog").entries;
}

/**
 * Parses pasted MCP JSON without writing (`parse_mcp_json`).
 */
export async function parseMcpJson(
  client: DaemonClient,
  project: ProjectId,
  text: string,
): Promise<McpJsonParseDto> {
  const outcome = await client.request({
    type: "parse_mcp_json",
    project,
    text,
  });
  return expectOutput(outcome, "mcp_json_parsed", "parse_mcp_json").parsed;
}

/**
 * Adds servers from pasted JSON and returns vaulted key names (`add_mcp_servers_from_json`).
 */
export async function addMcpServersFromJson(
  client: DaemonClient,
  project: ProjectId,
  text: string,
  roles: RoleFilterDto,
): Promise<string[]> {
  const outcome = await client.request({
    type: "add_mcp_servers_from_json",
    project,
    text,
    roles,
  });
  return expectOutput(outcome, "mcp_json_added", "add_mcp_servers_from_json")
    .moved;
}

/**
 * Lists project skills, including the global library (`list_skills`).
 */
export async function listSkills(
  client: DaemonClient,
  project: ProjectId,
): Promise<SkillViewDto[]> {
  const outcome = await client.request({
    type: "list_skills",
    project,
  });
  return expectOutput(outcome, "skills", "list_skills").skills;
}

/**
 * Imports a skill. `global` writes the user library (`add_skill`).
 */
export async function addSkill(
  client: DaemonClient,
  project: ProjectId,
  input: SkillInputDto,
  global: boolean,
): Promise<SkillViewDto> {
  const outcome = await client.request({
    type: "add_skill",
    project,
    input,
    global,
  });
  return expectOutput(outcome, "skill", "add_skill").skill;
}

/**
 * Re-imports a stored skill from its source (`refresh_skill`).
 */
export async function refreshSkill(
  client: DaemonClient,
  project: ProjectId,
  name: string,
): Promise<SkillViewDto> {
  const outcome = await client.request({
    type: "refresh_skill",
    project,
    name,
  });
  return expectOutput(outcome, "skill", "refresh_skill").skill;
}

/**
 * Removes a stored skill (`remove_skill`).
 */
export async function removeSkill(
  client: DaemonClient,
  project: ProjectId,
  name: string,
): Promise<void> {
  const outcome = await client.request({
    type: "remove_skill",
    project,
    name,
  });
  expectOutput(outcome, "done", "remove_skill");
}

/**
 * Replaces the role filter of a project skill (`set_skill_roles`).
 */
export async function setSkillRoles(
  client: DaemonClient,
  project: ProjectId,
  name: string,
  roles: RoleFilterDto,
): Promise<SkillViewDto> {
  const outcome = await client.request({
    type: "set_skill_roles",
    project,
    name,
    roles,
  });
  return expectOutput(outcome, "skill", "set_skill_roles").skill;
}
