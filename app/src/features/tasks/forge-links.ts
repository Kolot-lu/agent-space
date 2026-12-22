import { cleanup, effect, signal } from "nsh";
import { getForge, onForgeChanged, type DaemonClient } from "../../api";
import type { ForgeLinkDto, ProjectId, TaskId } from "../../generated";
import type { ChipTone } from "../../ui";

/** One pull-request chip: copy and tone for a task card or the Review tab. */
export type PrChip = {
  readonly label: string;
  readonly tone: ChipTone;
  readonly accessibilityLabel: string;
};

/** Adds `link` or replaces the one with the same id. */
export function upsertLink(
  list: readonly ForgeLinkDto[],
  link: ForgeLinkDto,
): ForgeLinkDto[] {
  const index = list.findIndex((item) => item.id === link.id);
  if (index < 0) {
    return [...list, link];
  }
  return list.map((item) => (item.id === link.id ? link : item));
}

/** Pull-request links of `task`, open ones first. */
export function pullRequestsOf(
  links: readonly ForgeLinkDto[],
  task: TaskId,
): ForgeLinkDto[] {
  const mine = links.filter(
    (link) => link.task === task && link.kind.type === "pull_request",
  );
  return [...mine.filter(isOpen), ...mine.filter((link) => !isOpen(link))];
}

/** Unresolved review threads of the pull request behind `pr`. */
export function openThreads(
  links: readonly ForgeLinkDto[],
  pr: ForgeLinkDto,
): number {
  return links.filter(
    (link) =>
      link.kind.type === "thread" &&
      link.kind.pr === pr.number &&
      link.repo === pr.repo &&
      link.state === "open",
  ).length;
}

/** "CI passing", "CI running", "CI failed", "No CI", or the final state. */
export function prStatusText(link: ForgeLinkDto): string {
  if (link.state === "merged") {
    return "Merged";
  }
  if (link.state === "closed") {
    return "Closed";
  }
  switch (link.ci.type) {
    case "success":
      return "CI passing";
    case "pending":
      return "CI running";
    case "failure":
      return "CI failed";
    case "none":
      return "No CI";
  }
}

/** Chip copy for a pull-request link; a blocked link reads as a warning. */
export function prChipOf(link: ForgeLinkDto): PrChip {
  const status = prStatusText(link);
  const blocked = link.blocked != null && link.blocked !== "";
  const failed = link.ci.type === "failure" && link.state === "open";
  const tone: ChipTone = failed ? "fail" : blocked ? "warning" : "default";
  const label = `PR #${link.number} · ${status}`;
  return {
    label,
    tone,
    accessibilityLabel: blocked
      ? `Pull request ${link.number}, ${status}, blocked: ${link.blocked}`
      : `Pull request ${link.number}, ${status}`,
  };
}

function isOpen(link: ForgeLinkDto): boolean {
  return link.state === "open";
}

/** Live forge links of one project; empty until the first load answers. */
export function bindForgeLinks(options: {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
}): () => readonly ForgeLinkDto[] {
  const links = signal<readonly ForgeLinkDto[]>([]);
  effect(() => {
    const client = options.client();
    const project = options.project();
    let alive = true;
    void getForge(client, project)
      .then((view) => {
        if (alive) {
          links.set(view.links);
        }
      })
      .catch(() => undefined);
    const stop = onForgeChanged(client, (changed, link) => {
      if (changed === project) {
        links.update((list) => upsertLink(list, link));
      }
    });
    cleanup(() => {
      alive = false;
      stop();
    });
  });
  return links;
}
