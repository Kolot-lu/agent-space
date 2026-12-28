import { cleanup, effect, signal, untracked } from "nsh";
import { listAgents, listReports, listTasks, watchLink, type DaemonClient } from "../../api";
import type { Agent, Event, ProjectId, ReportDto, Task } from "../../generated";
import { waitUntilOpen } from "../storage/wait-open";

/** Reports read to tell where work was last finished. */
const RECENT_REPORTS = 200;

/** Changes that come in a burst are read once. */
const SETTLE_MS = 200;

function upsert<T extends { readonly id: string }>(list: readonly T[], item: T): T[] {
  return list.some((known) => known.id === item.id)
    ? list.map((known) => (known.id === item.id ? item : known))
    : [...list, item];
}

/**
 * The project's tasks, agents and recent reports, kept live. `onTasksChanged` runs shortly
 * after a task changed, for figures the daemon computes. Call from a component body.
 */
export function createPlanWork(options: {
  readonly client: () => DaemonClient;
  readonly projectId: () => ProjectId;
  readonly onTasksChanged: () => void;
}) {
  /** `null` until read. */
  const tasks = signal<Task[] | null>(null);
  const agents = signal<Agent[]>([]);
  const reports = signal<ReportDto[]>([]);
  const link = watchLink(options.client);

  effect(() => {
    const client = options.client();
    const project = options.projectId();
    // Read again once a lost link is back.
    link.returns();
    let stale = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    /** Tasks saved or deleted while the list is being read. */
    let early: Event[] = [];

    function apply(event: Event): void {
      const known = untracked(() => tasks());
      if (known == null) {
        early.push(event);
      } else if (event.type === "task_saved") {
        tasks.set(upsert(known, event.task));
      } else if (event.type === "task_deleted") {
        tasks.set(known.filter((task) => task.id !== event.id));
      }
    }

    async function load(): Promise<void> {
      try {
        await waitUntilOpen(client, () => !stale);
        if (stale) {
          return;
        }
        const [list, team, recent] = await Promise.all([
          listTasks(client, project),
          listAgents(client, project, true),
          listReports(client, project, undefined, RECENT_REPORTS),
        ]);
        if (stale) {
          return;
        }
        tasks.set(list);
        agents.set(team);
        reports.set(recent);
        early.splice(0).forEach(apply);
      } catch {
        // The overview load reports a daemon that cannot be asked.
      }
    }

    function changed(event: Event): void {
      apply(event);
      if (timer != null) {
        clearTimeout(timer);
      }
      timer = setTimeout(options.onTasksChanged, SETTLE_MS);
    }

    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type === "task_saved" && event.task.project_id === project) {
        changed(event);
      } else if (event.type === "task_deleted") {
        changed(event);
      } else if (event.type === "agent_saved" && event.agent.project_id === project) {
        agents.set(upsert(untracked(() => agents()), event.agent));
      } else if (event.type === "report_created" && event.report.project === project) {
        reports.set(upsert(untracked(() => reports()), event.report));
      } else if (event.type === "plan_changed" && event.project === project) {
        void load();
      }
    });
    queueMicrotask(() => void load());

    cleanup(() => {
      stale = true;
      unsubscribe();
      if (timer != null) {
        clearTimeout(timer);
      }
    });
  });

  return {
    tasks: () => tasks(),
    agents: () => agents(),
    reports: () => reports(),
  };
}

export type PlanWork = ReturnType<typeof createPlanWork>;
