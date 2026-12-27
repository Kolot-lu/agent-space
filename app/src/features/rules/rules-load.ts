import {
  getModelSettings,
  getLastRuleBatch,
  getPlanOverview,
  listAgents,
  listRuleConflicts,
  listRules,
  listStaleRules,
  type DaemonClient,
} from "../../api";
import type {
  Agent,
  ProjectId,
  RuleBatch,
  RulePairIssue,
  RuleView,
  StaleRule,
} from "../../generated";
import type { PlanNodeName } from "./rules-copy";

export type RulesSnapshot = {
  readonly active: readonly RuleView[];
  readonly proposed: readonly RuleView[];
  /** Rejected or retired rules, which the user can restore to Proposed. */
  readonly retired: readonly RuleView[];
  readonly conflicts: readonly RulePairIssue[];
  readonly stale: readonly StaleRule[];
  readonly agents: readonly Agent[];
  readonly nodes: readonly PlanNodeName[];
  readonly roles: readonly string[];
  /** Newest coordinator batch that can still be undone. */
  readonly batch: RuleBatch | null;
};

/** Loads lists, counters and picker data for the Rules screen. */
export async function loadRulesSnapshot(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<RulesSnapshot> {
  const [active, proposed, retired, conflicts, stale, agents, overview, settings, batch] =
    await Promise.all([
      listRules(client, { projectId, statuses: ["active"] }),
      listRules(client, { projectId, statuses: ["proposed"] }),
      listRules(client, { projectId, statuses: ["retired"] }),
      listRuleConflicts(client, projectId),
      listStaleRules(client, projectId),
      listAgents(client, projectId, true),
      getPlanOverview(client, projectId),
      getModelSettings(client, projectId),
      // An older daemon has no batches; the Rules screen still works without the undo row.
      getLastRuleBatch(client, projectId).catch(() => null),
    ]);
  const nodes: PlanNodeName[] = overview.nodes.map((view) => ({
    id: view.node.id,
    title: view.node.title,
    kind: view.node.kind,
  }));
  const roles = uniqueRoles(
    settings.roles.map((item) => item.role),
    agents.filter((agent) => agent.removed_at == null).map((agent) => agent.role),
  );
  return { active, proposed, retired, conflicts, stale, agents, nodes, roles, batch };
}

function uniqueRoles(
  fromSettings: readonly string[],
  fromAgents: readonly string[],
): string[] {
  const names = new Set<string>();
  for (const role of [...fromSettings, ...fromAgents]) {
    if (role.trim() !== "") {
      names.add(role);
    }
  }
  return [...names].sort();
}
