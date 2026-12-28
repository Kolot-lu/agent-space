import type {
  TemplateChangeDto,
  TemplateCountsDto,
  TemplateDto,
  TemplateOriginDto,
  TemplatePreviewDto,
  TemplateSummaryDto,
} from "../../../generated";

export type TemplateTab = "all" | "starter" | "imported";

export const TEMPLATE_TABS: readonly {
  readonly value: TemplateTab;
  readonly label: string;
}[] = [
  { value: "all", label: "All" },
  { value: "starter", label: "Starter" },
  { value: "imported", label: "Imported" },
];

/** Chip text for where a template comes from. */
export function originLabel(origin: TemplateOriginDto): string {
  switch (origin.type) {
    case "starter":
      return "Starter";
    case "git":
      return "Imported · git";
    default:
      return "Imported · file";
  }
}

export function isImported(template: TemplateSummaryDto): boolean {
  return template.origin.type !== "starter";
}

export function matchesTab(template: TemplateSummaryDto, tab: TemplateTab): boolean {
  return tab === "all" || (tab === "starter") === !isImported(template);
}

/** "3 roles · 7 rules · 1 MCP · 1 skill". */
export function countsLine(counts: TemplateCountsDto): string {
  const roles = `${counts.roles} ${counts.roles === 1 ? "role" : "roles"}`;
  const rules = `${counts.rules} ${counts.rules === 1 ? "rule" : "rules"}`;
  const skills = `${counts.skills} ${counts.skills === 1 ? "skill" : "skills"}`;
  return `${roles} · ${rules} · ${counts.mcp_servers} MCP · ${skills}`;
}

/** Where an imported template was read from, for the detail panel. */
export function originDetail(origin: TemplateOriginDto): string {
  if (origin.type === "starter") {
    return "Ships with Kolot Agent Space";
  }
  if (origin.type === "git") {
    return origin.path != null && origin.path !== "" ? `${origin.url} · ${origin.path}` : origin.url;
  }
  return origin.path;
}

export type ChangeMark = "+" | "~" | "=";

export function changeMark(change: TemplateChangeDto): ChangeMark {
  return change.op === "add" ? "+" : change.op === "keep" ? "~" : "=";
}

/** Row text for a preview line; the daemon label already names the kind ("Role reviewer · Claude opus"). */
export function changeText(change: TemplateChangeDto): string {
  return change.label;
}

/** "4 changes · 2 skipped". */
export function previewSummary(preview: TemplatePreviewDto): string {
  const changes = `${preview.added} ${preview.added === 1 ? "change" : "changes"}`;
  return `${changes} · ${preview.skipped} skipped`;
}

export function applyLabel(preview: TemplatePreviewDto | null): string {
  const n = preview?.added ?? 0;
  return n === 0 ? "Apply" : `Apply ${n} ${n === 1 ? "change" : "changes"}`;
}

/** First rules shown in the detail panel before "+ N more". */
export const RULES_SHOWN = 4;

export function ruleLines(template: TemplateDto): { readonly shown: readonly string[]; readonly more: number } {
  return {
    shown: template.rules.slice(0, RULES_SHOWN).map((rule) => rule.title),
    more: Math.max(0, template.rules.length - RULES_SHOWN),
  };
}

/** MCP server and skill names as one chip list. */
export function toolChips(template: TemplateDto): readonly string[] {
  return [
    ...template.mcp_servers.map((server) => `MCP · ${server.name}`),
    ...template.skills.map((skill) => skill.name),
  ];
}

/** "claude" → "Claude". */
export function providerLabel(provider: string): string {
  return provider === "" ? provider : `${provider.charAt(0).toUpperCase()}${provider.slice(1)}`;
}
