import type { DeviceRecord, PermissionRequest, Project, QuestionDto } from "../../generated";

export const VPS: DeviceRecord = {
  id: "dev-vps",
  name: "vps-hetzner",
  daemon_key: "dnBzLWtleQ==",
  transport: { kind: "ssh", target: "deploy@vps.example.invalid", remote_port: 7420 },
  permission: "full",
  added_at: 1,
  last_seen: 1_700_000_000_000,
};

export const HOME_PC: DeviceRecord = {
  id: "dev-home",
  name: "home-pc",
  daemon_key: "aG9tZQ==",
  transport: { kind: "iroh", endpoint_id: "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk" },
  permission: "view_only",
  added_at: 1,
  last_seen: 1_699_990_000_000,
};

export function project(id: string, name: string, root: string): Project {
  return {
    id,
    name,
    created_at: 1,
    root,
    icon: { kind: "monogram" },
    isolation: "in_place",
    coordinator_can_edit_identity: true,
    repos: [],
  };
}

export function permission(id: string, agent: string, title: string, at: number): PermissionRequest {
  return {
    id,
    agent_id: agent,
    tool_title: title,
    description: title,
    options: [],
    status: { type: "pending" },
    created_at: at,
  };
}

export function question(id: string, project: string, text: string, at: number): QuestionDto {
  return {
    id,
    project,
    task: null,
    asker: "agent-q",
    text,
    context: null,
    blocking: true,
    status: "escalated",
    answer: null,
    inbox_message: null,
    escalate_note: null,
    created_at: at,
    updated_at: at,
    answered_at: null,
    escalated_at: null,
  } as QuestionDto;
}
