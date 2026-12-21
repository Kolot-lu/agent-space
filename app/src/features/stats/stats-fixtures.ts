import type {
  ModelHintDto,
  ModelSettings,
  ModelStatsDto,
  ModelStatsRowDto,
  Project,
  ProviderInfo,
} from "../../generated";
import { SAMPLE_PROVIDERS } from "../settings/sample-models";
import { SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

export const STATS_PROJECT_LANDING: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "22222222-2222-4222-8222-222222222222",
  name: "landing",
};

export const STATS_PROJECTS: readonly Project[] = [
  SAMPLE_WORKSPACE_PROJECT,
  STATS_PROJECT_LANDING,
];

export const STATS_PROVIDERS: readonly ProviderInfo[] = [
  { ...SAMPLE_PROVIDERS[0]!, display_name: "Claude Code" },
  { ...SAMPLE_PROVIDERS[1]!, display_name: "Cursor Agent" },
  { ...SAMPLE_PROVIDERS[2]!, display_name: "Codex CLI" },
];

function row(
  provider: string,
  model: string,
  role: string,
  tasks: number,
  firstPass: number,
  rework: number,
  s: number | null,
  m: number | null,
  l: number | null,
  tokens: number,
  estimated = false,
): ModelStatsRowDto {
  return {
    provider,
    model,
    role,
    tasks,
    first_pass_percent: firstPass,
    rework_avg: rework,
    active_avg: { s, m, l },
    active_estimated: estimated,
    tokens_per_task: tokens,
  };
}

const MIN = 60_000;

export const STATS_ROWS: readonly ModelStatsRowDto[] = [
  row("claude", "opus", "backend", 4, 88, 0.1, 31 * MIN, 80 * MIN, 185 * MIN, 540_000),
  row("claude", "sonnet", "backend", 14, 79, 0.3, 38 * MIN, 110 * MIN, 250 * MIN, 190_000),
  row("codex", "gpt-5-codex", "tests", 6, 83, 0.2, 25 * MIN, 55 * MIN, null, 70_000),
  row("claude", "sonnet", "frontend", 5, 78, 0.3, 40 * MIN, 105 * MIN, null, 180_000),
  row("cursor", "gpt-5", "frontend", 9, 76, 0.4, 42 * MIN, 120 * MIN, null, 90_000),
  row("claude", "haiku", "tests", 3, 61, 0.9, 20 * MIN, null, null, 20_000, true),
];

export const STATS_HINT: ModelHintDto = {
  role: "frontend",
  suggested_provider: "cursor",
  suggested_model: "gpt-5",
  current_provider: "claude",
  current_model: "sonnet",
  suggested_tokens_per_task: 90_000,
  current_tokens_per_task: 180_000,
  suggested_first_pass: 76,
  current_first_pass: 78,
};

export const STATS_WITH_HINT: ModelStatsDto = {
  rows: [...STATS_ROWS],
  hints: [STATS_HINT],
  unattributed: 2,
};

export const STATS_ALL_PROJECTS: ModelStatsDto = {
  rows: [...STATS_ROWS],
  hints: [],
  unattributed: 2,
};

export const STATS_EMPTY: ModelStatsDto = {
  rows: [],
  hints: [],
  unattributed: 0,
};

export const STATS_AFTER_HINT: ModelStatsDto = {
  rows: [...STATS_ROWS],
  hints: [],
  unattributed: 2,
};

export const STATS_MODEL_SETTINGS: ModelSettings = {
  global: {
    coordinator: { provider: "claude", model: "sonnet" },
    worker: { provider: "claude", model: "sonnet" },
  },
  roles: [
    {
      role: "frontend",
      model: { provider: "cursor", model: "gpt-5" },
    },
  ],
};
