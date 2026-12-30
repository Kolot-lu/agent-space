import type { Agent, AgentId, CommandRun, Project, Task, TaskId } from "../../generated";

/** What a row needs to name who started a run and to open them. */
export type RunContext = {
  readonly projects?: readonly Project[] | null;
  readonly agents?: readonly Agent[] | null;
  readonly tasks?: readonly Task[] | null;
  readonly onOpenAgent?: (agent: AgentId, project: CommandRun["project"]) => void;
  readonly onOpenTask?: (task: TaskId, project: CommandRun["project"]) => void;
};

/** What the name reads when the agent is gone and the run never stored one. */
export const REMOVED_AGENT = "removed agent";

/** Who started a run, what for and for which task, as the rows show it. */
export type RunWho = {
  /** "you" for a run started from the app. */
  readonly agentName: string;
  /** The agent to open; null when it is gone or the run is the user's. */
  readonly agentId: AgentId | null;
  /** Provider of the agent's model, for its logo; null when the agent is not known. */
  readonly provider: string | null;
  readonly taskId: TaskId | null;
  readonly taskTitle: string | null;
  /** The caller's one-line purpose, or a short label made from the command. */
  readonly headline: string;
  /** Whether `headline` is the caller's own text. */
  readonly described: boolean;
};

/**
 * Resolves the row's people from agents and tasks the app already holds: no request, and no
 * tokens spent. A removed agent keeps the name stored on the run.
 */
export function describeRun(
  run: CommandRun,
  agents: readonly Agent[] | null | undefined,
  tasks: readonly Task[] | null | undefined,
): RunWho {
  const agent =
    run.agent == null ? undefined : agents?.find((item) => item.id === run.agent);
  const live = agent != null && agent.removed_at == null;
  const task = run.task == null ? undefined : tasks?.find((item) => item.id === run.task);
  const description = run.description?.trim() ?? "";
  return {
    agentName:
      run.agent == null ? "you" : (agent?.name ?? run.agent_name ?? REMOVED_AGENT),
    agentId: live ? agent.id : null,
    provider: agent?.model.provider ?? null,
    taskId: task != null ? task.id : null,
    taskTitle: task?.title ?? null,
    headline: description !== "" ? description : commandLabel(run.argv),
    described: description !== "",
  };
}

const SHELLS = new Set(["sh", "bash", "zsh", "fish", "dash"]);

/**
 * A short name for a command when nobody wrote a description: the program and its first
 * words, such as "cargo test" for `nice -n 15 cargo test -p kas-app`. A shell script is
 * named by what it is, not by its text.
 */
export function commandLabel(argv: readonly string[]): string {
  const words = withoutWrappers(argv);
  const program = baseName(words[0] ?? "");
  if (program === "") {
    return "Command";
  }
  if (SHELLS.has(program) && words.includes("-c")) {
    return `${program} script`;
  }
  const rest = words.slice(1).filter((word) => !word.startsWith("-"));
  return [program, ...rest.slice(0, 1)].join(" ");
}

/** `nice -n 15 cmd …` and `env A=b cmd …` run `cmd`: name that. */
function withoutWrappers(argv: readonly string[]): string[] {
  let words = [...argv];
  for (;;) {
    const program = baseName(words[0] ?? "");
    if (program === "nice") {
      words = words.slice(1);
      while (words[0]?.startsWith("-")) {
        words = words.slice(words[0] === "-n" ? 2 : 1);
      }
    } else if (program === "env") {
      words = words.slice(1);
      while (words[0] != null && (words[0].startsWith("-") || words[0].includes("="))) {
        words = words.slice(1);
      }
    } else {
      return words;
    }
  }
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? "";
}

/**
 * The home folder shown as `~`. The app does not know the daemon's home folder (it may be on
 * another computer), so the usual shapes are recognised: /Users/name, /home/name and
 * C:\Users\name, wherever they start a path inside the text.
 */
export function tildeHome(text: string): string {
  return text.replace(
    /(^|[\s='"(:])(?:\/Users\/[^/\s'"]+|\/home\/[^/\s'"]+|[A-Za-z]:\\Users\\[^\\\s'"]+)(?=[/\\\s'")]|$)/g,
    "$1~",
  );
}
