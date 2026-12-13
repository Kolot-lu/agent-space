import type { ModelDefaults, ModelOption, ModelSettings, ProviderInfo } from "../../generated";

/** Providers used by settings fixtures: two with MCP, one without. */
export const SAMPLE_PROVIDERS: readonly ProviderInfo[] = [
  {
    id: "claude",
    display_name: "Claude Code",
    supports_mcp: true,
    availability: "available",
  },
  {
    id: "cursor",
    display_name: "Cursor Agent",
    supports_mcp: true,
    availability: "available",
  },
  {
    id: "codex",
    display_name: "Codex CLI",
    supports_mcp: false,
    availability: "planned",
  },
];

/** Models per provider. First cursor model has no efforts; claude's first does. */
export const SAMPLE_MODELS: Readonly<Record<string, readonly ModelOption[]>> = {
  claude: [
    { id: "opus", reasoning_efforts: ["low", "medium", "high"] },
    { id: "sonnet", reasoning_efforts: [] },
  ],
  cursor: [
    { id: "gpt-5", reasoning_efforts: [] },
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
