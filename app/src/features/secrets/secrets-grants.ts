import type { Agent, ChangesetDto } from "../../generated";
import type { SecretGrantRequest } from "./secrets-controller";

/** Pending SetSecretRoles items shown as grant requests. */
export function grantRequests(
  sheets: readonly ChangesetDto[],
  agents: readonly Agent[],
): SecretGrantRequest[] {
  const out: SecretGrantRequest[] = [];
  for (const sheet of sheets) {
    for (const item of sheet.items) {
      if (item.status !== "pending" || item.kind.type !== "set_secret_roles") {
        continue;
      }
      const agentId = sheet.author.type === "agent" ? sheet.author.agent : null;
      const agent = agents.find((row) => row.id === agentId);
      const agentName = agent?.name ?? "agent";
      out.push({
        changesetId: sheet.id,
        index: item.index,
        secret: item.kind.secret,
        name: item.kind.name,
        agentId,
        agentName,
        agentRole: agent?.role ?? agentName,
        reason: sheet.reason,
      });
    }
  }
  return out;
}
