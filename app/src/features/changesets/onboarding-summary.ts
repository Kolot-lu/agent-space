import type {
  OnboardingFindingsDto,
  OnboardingStackKindDto,
  RepoOnboardingFindingsDto,
} from "../../generated";

export type DetectorRow = {
  readonly id: string;
  readonly name: string;
  readonly result: string;
  readonly detail: string;
};

const STACK_LABEL: Record<OnboardingStackKindDto, string> = {
  rust: "Rust",
  node: "TypeScript",
  python: "Python",
  go: "Go",
  java_kotlin: "Java / Kotlin",
  swift: "Swift",
  ruby: "Ruby",
  php: "PHP",
  dotnet: ".NET",
};

/** Detector rows shown while onboarding runs and after findings arrive. */
export function detectorRows(
  findings: OnboardingFindingsDto | null,
  scanning: boolean,
): readonly DetectorRow[] {
  if (findings == null) {
    return DETECTOR_STEPS.map((step) => ({
      id: step.id,
      name: step.name,
      result: scanning ? "Scanning…" : "Waiting",
      detail: "",
    }));
  }
  return summarizeFindings(findings);
}

export function summarizeFindings(
  findings: OnboardingFindingsDto,
): readonly DetectorRow[] {
  const repos = findings.repos;
  return [
    {
      id: "repos",
      name: "Git repositories",
      result: countLabel(repos.length, "repo", "repos") + " found",
      detail: "",
    },
    {
      id: "stack",
      name: "Languages & stack",
      result: stackLabel(repos),
      detail: manifestsOf(repos),
    },
    {
      id: "rules",
      name: "Rule files",
      result: countLabel(ruleCount(repos), "rule file", "rule files"),
      detail: rulePaths(repos),
    },
    {
      id: "secrets",
      name: "Secrets",
      result: envResult(repos),
      detail: "key names only",
    },
    {
      id: "icons",
      name: "Icons",
      result: iconResult(repos),
      detail: repos.flatMap((repo) => repo.icons.map((icon) => icon.path)).join(" · "),
    },
    {
      id: "plans",
      name: "Plan-like files",
      result: `plan-like files: ${planCount(repos)}`,
      detail: planPaths(repos),
    },
  ];
}

const DETECTOR_STEPS = [
  { id: "repos", name: "Git repositories" },
  { id: "stack", name: "Languages & stack" },
  { id: "rules", name: "Rule files" },
  { id: "secrets", name: "Secrets" },
  { id: "icons", name: "Icons" },
  { id: "plans", name: "Plan-like files" },
] as const;

function envResult(repos: readonly RepoOnboardingFindingsDto[]): string {
  const files = repos.flatMap((repo) =>
    repo.env_files.filter((file) => !file.example),
  );
  const keys = files.reduce((sum, file) => sum + file.keys.length, 0);
  const offered = files.filter((file) => file.offered).length;
  return `${countLabel(files.length, ".env file", ".env files")} (${keys} keys) · ${offered} offered for import`;
}

function iconResult(repos: readonly RepoOnboardingFindingsDto[]): string {
  const icons = repos.flatMap((repo) => repo.icons);
  if (icons.length === 0) {
    return "No logo or icon files";
  }
  const usable = icons.filter((icon) => icon.usable).length;
  return `${countLabel(icons.length, "icon file", "icon files")} · ${usable} usable`;
}

function stackLabel(repos: readonly RepoOnboardingFindingsDto[]): string {
  const kinds = new Set<string>();
  for (const repo of repos) {
    for (const item of repo.stack) {
      kinds.add(STACK_LABEL[item.kind]);
    }
  }
  if (kinds.size === 0) {
    return "No stack manifests";
  }
  return [...kinds].join(" + ");
}

function manifestsOf(repos: readonly RepoOnboardingFindingsDto[]): string {
  return repos
    .flatMap((repo) => repo.stack.map((item) => item.manifest))
    .join(" · ");
}

function ruleCount(repos: readonly RepoOnboardingFindingsDto[]): number {
  return repos.reduce((sum, repo) => sum + repo.rule_files.length, 0);
}

function rulePaths(repos: readonly RepoOnboardingFindingsDto[]): string {
  return repos.flatMap((repo) => repo.rule_files.map((file) => file.path)).join(" · ");
}

function planCount(repos: readonly RepoOnboardingFindingsDto[]): number {
  return repos.reduce((sum, repo) => sum + repo.plan_files.length, 0);
}

function planPaths(repos: readonly RepoOnboardingFindingsDto[]): string {
  return repos.flatMap((repo) => repo.plan_files.map((file) => file.path)).join(" · ");
}

function countLabel(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}
