/**
 * Static copy and catalog order for first-run provider cards.
 * Ids match the daemon catalog; display names fall back when the catalog is empty.
 */

export type ProviderMeta = {
  readonly id: string;
  readonly displayName: string;
  readonly blurb: string;
  readonly plan: string;
  readonly sizeHint?: string;
  readonly sourceHint?: string;
  /** Plain-text hint when no URL opener command exists. */
  readonly apiKeyHelp: string;
};

/** Usable providers shown as full setup cards (fixed order). */
export const SETUP_PROVIDER_IDS: readonly string[] = ["claude", "cursor"];

/** Coming-soon tile order from the design (H2). */
export const COMING_SOON_PROVIDER_IDS: readonly string[] = [
  "codex",
  "opencode",
  "antigravity",
  "kimi",
  "grok",
  "pi",
  "devin",
  "muse",
  "cline",
  "copilot",
];

const META: Record<string, ProviderMeta> = {
  claude: {
    id: "claude",
    displayName: "Claude Code",
    blurb: "Anthropic's coding agent",
    plan: "Uses your Claude Pro/Max subscription or an API key.",
    sizeHint: "48 MB",
    sourceHint: "anthropic.com",
    apiKeyHelp: "Create a key at console.anthropic.com, then paste it here.",
  },
  cursor: {
    id: "cursor",
    displayName: "Cursor Agent",
    blurb: "Cursor's agent, runs without the editor open",
    plan: "Uses your Cursor subscription.",
    sizeHint: "62 MB",
    sourceHint: "cursor.com",
    apiKeyHelp: "Cursor Agent uses your Cursor subscription; API keys are optional when supported.",
  },
  codex: {
    id: "codex",
    displayName: "Codex CLI",
    blurb: "OpenAI's coding agent",
    plan: "Uses your ChatGPT Plus/Pro plan or an API key.",
    apiKeyHelp: "Create a key at platform.openai.com.",
  },
  opencode: {
    id: "opencode",
    displayName: "opencode",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  antigravity: {
    id: "antigravity",
    displayName: "Antigravity CLI",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  kimi: {
    id: "kimi",
    displayName: "Kimi Code",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  grok: {
    id: "grok",
    displayName: "Grok Build",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  pi: {
    id: "pi",
    displayName: "Pi",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  devin: {
    id: "devin",
    displayName: "Devin CLI",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  muse: {
    id: "muse",
    displayName: "Muse Code",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  cline: {
    id: "cline",
    displayName: "Cline",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
  copilot: {
    id: "copilot",
    displayName: "GitHub Copilot CLI",
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  },
};

/**
 * Static meta for a provider id, or a monogram fallback.
 */
export function providerMeta(id: string): ProviderMeta {
  const known = META[id];
  if (known != null) {
    return known;
  }
  return {
    id,
    displayName: id,
    blurb: "",
    plan: "",
    apiKeyHelp: "",
  };
}
