import type {
  ModelDefaults,
  ModelOption,
  ModelSettings,
  ProviderInfo,
  RoleModel,
} from "../../generated";

function provider(
  id: string,
  displayName: string,
  availability: ProviderInfo["availability"],
  supportsMcp: boolean,
): ProviderInfo {
  return {
    id,
    display_name: displayName,
    supports_mcp: supportsMcp,
    availability,
  };
}

/** Providers used by settings fixtures: two with MCP, one without. */
export const SAMPLE_PROVIDERS: readonly ProviderInfo[] = [
  provider("claude", "Claude Code", "available", true),
  provider("cursor", "Cursor Agent", "available", true),
  provider("codex", "Codex CLI", "planned", false),
];

/** Full catalog fixture for the gallery (display names from the daemon). */
export const SAMPLE_CATALOG_PROVIDERS: readonly ProviderInfo[] = [
  ...SAMPLE_PROVIDERS,
  provider("opencode", "opencode", "available", false),
  provider("antigravity", "Antigravity CLI", "planned", false),
  provider("kimi", "Kimi Code", "planned", false),
  provider("grok", "Grok Build", "planned", false),
  provider("pi", "Pi", "planned", false),
  provider("devin", "Devin CLI", "planned", false),
  provider("muse", "Muse Code", "planned", false),
  provider("cline", "Cline", "planned", false),
  provider("copilot", "GitHub Copilot CLI", "planned", false),
];

/** Models per provider. First cursor model has no efforts; claude's first does. */
export const SAMPLE_MODELS: Readonly<Record<string, readonly ModelOption[]>> = {
  claude: [
    { id: "opus", reasoning_efforts: ["low", "medium", "high"] },
    { id: "sonnet", reasoning_efforts: [] },
  ],
  cursor: [
    { id: "gpt-5", reasoning_efforts: [] },
    { id: "default[]", display_name: "Auto", reasoning_efforts: [] },
    {
      id: "grok-4.7[context=256k,reasoning_effort=high,fast=true]",
      display_name: "Grok 4.7",
      reasoning_efforts: ["high"],
    },
    {
      id: "grok-4.7[context=256k,reasoning_effort=high,fast=false]",
      display_name: "Grok 4.7",
      reasoning_efforts: ["high"],
    },
    { id: "composer", reasoning_efforts: ["low", "high"] },
  ],
  codex: [{ id: "gpt-5-codex", reasoning_efforts: ["medium", "high"] }],
};

/** Global defaults: coordinator with an effort, worker without one. */
export const SAMPLE_GLOBAL_DEFAULTS: ModelDefaults = {
  coordinator: { provider: "claude", model: "opus", reasoning_effort: "high" },
  worker: { provider: "claude", model: "sonnet" },
};

/**
 * Settings snapshot with global defaults and no project or role overrides.
 */
export function sampleModelSettings(): ModelSettings {
  return {
    global: {
      coordinator: { ...SAMPLE_GLOBAL_DEFAULTS.coordinator },
      worker: { ...SAMPLE_GLOBAL_DEFAULTS.worker },
    },
    roles: [],
  };
}

/** Role rows on Cursor `default[]` for Agents & roles visual review. */
export const SAMPLE_CURSOR_AUTO_ROLES: readonly RoleModel[] = [
  { role: "backend", model: { provider: "cursor", model: "default[]" } },
  { role: "frontend", model: { provider: "cursor", model: "default[]" } },
];
