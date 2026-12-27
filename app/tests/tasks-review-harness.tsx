import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { FakeWebSocket } from "../src/api/fake-socket";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
  WorkspaceScreen,
} from "../src/features/workspace";
import { Button } from "../src/ui";
import { TopBar } from "../src/shell/top-bar";
import type { MergeEntryDto } from "../src/generated";
import {
  bindTasksReviewFakeDaemon,
  type TasksReviewDaemon,
} from "./tasks-review-fake-daemon";
import {
  REVIEW_PROJECT,
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
  REVIEW_TASK_CP_DONE,
  REVIEW_TASK_CP_EMPTY,
  REVIEW_TASK_CP_NONE,
  REVIEW_TASK_EMPTY,
  REVIEW_TASK_INPLACE,
  REVIEW_TASK_TODO,
} from "./tasks-review-sample";

export const LONG_TITLES = [
  "Keep the review panel readable when a task carries a very long title that has to wrap onto several lines",
  "Move the repository access settings next to the role they belong to so nobody has to search for them",
  "Say on the memory page that a project waits for its turn while another one is being indexed",
];

export const APPROVE_REFUSAL = `approve "${LONG_TITLES[0]}" first: it was handed in earlier by the same agent and is not approved yet`;

export type TasksReviewHarnessView =
  | "board"
  | "spec"
  | "review-clean"
  | "review-conflicts"
  | "review-merged"
  | "review-dirty"
  | "review-queued"
  | "review-merge-checking"
  | "review-merge-blocked"
  | "review-merge-queued"
  | "review-approve-conflicts"
  | "review-inplace"
  | "review-empty"
  | "review-may-include-one"
  | "review-may-include-long"
  | "review-refused"
  | "checkpoints"
  | "checkpoints-empty"
  | "checkpoints-inplace"
  | "checkpoints-none"
  | "checkpoints-done"
  | "checkpoints-no-pause"
  | "timeline"
  | "timeline-empty"
  | "timeline-error"
  | "timeline-truncated";

/**
 * Real app shell (top bar + workspace) seeded for task review tests/screenshots.
 */
export function mountTasksReviewView(view: TasksReviewHarnessView): void {
  function Harness() {
    const ready = signal(false);
    const lastCmd = signal("none");
    const cmdLog = signal("none");
    const socket = new FakeWebSocket({ autoOpen: true });
    const client = createDaemonClient({
      token: "test-token",
      autoReconnect: false,
      createSocket: () => socket as unknown as WebSocket,
    });
    const daemon: TasksReviewDaemon = bindTasksReviewFakeDaemon({
      socket,
      agents: SAMPLE_AGENTS,
      project: SAMPLE_WORKSPACE_PROJECT,
      onReady: () => ready.set(true),
      onCommand: (type) => {
        lastCmd.set(type);
        cmdLog.update((prev) =>
          `${prev} ${type}`.trim().split(" ").slice(-8).join(" "),
        );
      },
    });

    if (view === "review-merged") {
      daemon.setApproveOutcome({
        type: "done",
        merges: [
          {
            repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            repo_name: "shop-api",
            commit: "abcdef0123456789deadbeef",
          },
        ],
      });
    }
    if (view === "review-inplace") {
      daemon.setApproveOutcome({ type: "done", merges: [] });
    }
    if (view === "review-merge-queued") {
      daemon.setMergeQueue([
        queueEntry(REVIEW_TASK_CLEAN, "app", { type: "queued" }),
      ]);
    }
    if (view === "review-merge-checking") {
      daemon.setMergeQueue([
        queueEntry(REVIEW_TASK_CLEAN, "app", {
          type: "checking",
          done: 2,
          total: 3,
        }),
      ]);
    }
    if (view === "review-merge-blocked") {
      daemon.setMergeQueue([
        queueEntry(REVIEW_TASK_CLEAN, "app", {
          type: "checking",
          done: 2,
          total: 3,
        }),
        queueEntry(
          REVIEW_TASK_CLEAN,
          "api",
          { type: "blocked", reason: { type: "target_moving" } },
          "22222222-2222-4222-8222-222222222202",
        ),
      ]);
    }
    if (view === "review-may-include-one") {
      daemon.setMayInclude(["Add the export button"]);
    }
    if (view === "review-may-include-long") {
      daemon.setMayInclude(LONG_TITLES);
    }
    if (view === "review-refused") {
      daemon.setApproveRefusal(APPROVE_REFUSAL);
    }
    if (view === "review-queued") {
      daemon.setApproveOutcome({
        type: "queued",
        repos: [
          {
            repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            repo_name: "shop-api",
            position: 2,
          },
        ],
      });
    }
    if (view === "review-dirty") {
      daemon.setApproveOutcome({
        type: "target_dirty",
        repos: [
          {
            repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            repo_name: "shop-api",
            files: ["README.md", "Cargo.lock"],
          },
        ],
      });
    }
    if (
      view === "review-conflicts" ||
      view === "review-approve-conflicts"
    ) {
      daemon.setApproveOutcome({
        type: "conflicts",
        repos: [
          {
            repo: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            repo_name: "shop-api",
            files: ["app/src/api/tasks.ts"],
          },
        ],
      });
    }
    if (view === "checkpoints-no-pause") {
      daemon.setRollbackPaused(false);
    }
    if (view === "timeline-truncated") {
      daemon.setTimelineTruncated(true);
    }
    if (view === "timeline-error") {
      daemon.setTimelineFailOnce(true);
    }

    client.start();

    return (
      <View testID="tasks-review-harness" class="flex-1 bg-background">
        <TopBar
          screen="workspace"
          status="open"
          detail="connected"
          showBrand
          devMode={false}
          project={SAMPLE_WORKSPACE_PROJECT}
          projects={[SAMPLE_WORKSPACE_PROJECT]}
          ramPercent={42}
          cpuPercent={28}
          pendingPermissionCount={0}
          showQuickSwitcher
          onCommands={() => undefined}
          onGallery={() => undefined}
          onProjects={() => undefined}
          onNewProject={() => undefined}
          onSelectProject={() => undefined}
          onQuickSwitcher={() => undefined}
          onPermissions={() => undefined}
          onPanic={() => undefined}
        />
        <If when={ready()}>
          <View class="flex-1 min-h-0">
            <WorkspaceScreen
              project={SAMPLE_WORKSPACE_PROJECT}
              client={client}
              onBack={() => undefined}
            />
          </View>
        </If>
        {/* Off-screen helpers for interaction tests only — not visible in shots. */}
        <Text
          testID="tasks-review-last-cmd"
          class="absolute left-0 top-0 w-px h-px opacity-0"
        >
          {lastCmd()}
        </Text>
        <Text
          testID="tasks-review-cmd-log"
          class="absolute left-0 top-0 w-px h-px opacity-0"
        >
          {cmdLog()}
        </Text>
        <Button
          label="Bump review"
          size="sm"
          testID="tasks-review-sim-update"
          class="absolute left-0 top-0 w-px h-px opacity-0"
          onPress={() => {
            const current = daemon
              .tasks()
              .find((t) => t.id === REVIEW_TASK_CLEAN);
            if (current == null) {
              return;
            }
            daemon.pushTaskSaved({
              ...current,
              active_ms: current.active_ms + 60_000,
              summary: "New commits on the branch.",
            });
          }}
        />
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

export function seedTaskId(view: TasksReviewHarnessView): string {
  switch (view) {
    case "review-conflicts":
      return REVIEW_TASK_CONFLICTS;
    case "review-inplace":
    case "checkpoints-inplace":
      return REVIEW_TASK_INPLACE;
    case "review-empty":
      return REVIEW_TASK_EMPTY;
    case "spec":
    case "board":
      return REVIEW_TASK_TODO;
    case "checkpoints":
    case "checkpoints-no-pause":
      return REVIEW_TASK_CHECKPOINTS;
    case "checkpoints-empty":
      return REVIEW_TASK_CP_EMPTY;
    case "checkpoints-none":
      return REVIEW_TASK_CP_NONE;
    case "checkpoints-done":
      return REVIEW_TASK_CP_DONE;
    case "timeline":
    case "timeline-error":
    case "timeline-truncated":
      return REVIEW_TASK_CHECKPOINTS;
    case "timeline-empty":
      return REVIEW_TASK_TODO;
    default:
      return REVIEW_TASK_CLEAN;
  }
}

function queueEntry(
  task: string,
  repoName: string,
  step: MergeEntryDto["step"],
  id = "22222222-2222-4222-8222-222222222201",
): MergeEntryDto {
  const api = repoName === "api";
  return {
    id, project: REVIEW_PROJECT, task, repo_name: repoName, step,
    repo: api ? "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa02" : "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    branch: "kas/shop/backend", target: "main", attempts: 0, queued_at: 1, updated_at: 1,
  };
}
