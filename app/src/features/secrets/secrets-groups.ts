import type { Project, SecretDto, SecretUseDto } from "../../generated";

export type SecretGroup = {
  readonly key: string;
  readonly repo: string;
  readonly env: string;
  readonly secrets: readonly SecretDto[];
};

/** Groups secrets by repository (or Project) then environment. */
export function groupSecrets(
  secrets: readonly SecretDto[],
  project: Project,
): SecretGroup[] {
  const buckets = new Map<string, SecretDto[]>();
  for (const secret of secrets) {
    const repo = groupRepoName(secret, project);
    const key = `${repo}\0${secret.env}`;
    const list = buckets.get(key) ?? [];
    list.push(secret);
    buckets.set(key, list);
  }
  return [...buckets.entries()]
    .map(([key, rows]) => {
      const [repo, env] = key.split("\0");
      return {
        key,
        repo: repo ?? "Project",
        env: env ?? "",
        secrets: rows,
      };
    })
    .sort((a, b) =>
      a.repo === b.repo ? a.env.localeCompare(b.env) : a.repo.localeCompare(b.repo),
    );
}

/** Newest audit row for a secret, if any. */
export function lastUseOf(
  secretId: string,
  uses: readonly SecretUseDto[],
): SecretUseDto | undefined {
  return uses.find((row) => row.secret === secretId);
}

function groupRepoName(secret: SecretDto, project: Project): string {
  if (secret.scope.kind === "project") {
    return "Project";
  }
  const repoId = secret.scope.repo;
  return project.repos.find((repo) => repo.id === repoId)?.name ?? "repo";
}

/** Groups with more secrets than this start collapsed. */
export const COLLAPSE_ABOVE = 10;

/** Open state of a group: the user's explicit choice, else open when small. */
export function groupIsOpen(
  choice: boolean | undefined,
  count: number,
): boolean {
  return choice ?? count <= COLLAPSE_ABOVE;
}
