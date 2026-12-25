import { cleanup, effect, keymap, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, AgentId, FileChange, Task, TaskTimeline } from "../../generated";
import { runCheckpointDiff } from "./checkpoint-actions";
import { TaskDetailTimeline } from "./task-detail-timeline";
import { loadTimelineIfNeeded } from "./timeline-actions";
import { createTimelineQuestionMatch } from "./timeline-question-load";
import {
  PLAY_TICK_MS,
  buildPlayMap,
  entryIndexAtPlayhead,
  neighborEntryIndex,
  playMapDuration,
  playTimeToTaskTime,
  taskTimeToPlayTime,
  type ReplaySpeed,
} from "./timeline-helpers";

export type TaskDetailTimelineHostProps = {
  readonly task: Task;
  readonly client: DaemonClient;
  readonly active: boolean;
  readonly fingerprint: string;
  readonly agents?: readonly Agent[];
  readonly onOpenAgent?: (agentId: AgentId) => void;
};

/**
 * Owns timeline tab state: load, replay clock, selection and diff.
 */
export function TaskDetailTimelineHost(props: TaskDetailTimelineHostProps) {
  const timeline = signal<TaskTimeline | null>(null);
  const playing = signal(false);
  const playhead = signal(0);
  const loading = signal(false);
  const playClock = signal(0);
  const speed = signal<ReplaySpeed>(1);
  const error = signal<string | null>(null);
  const selectedIndex = signal<number | null>(null);
  const loadedFingerprint = signal<string | null>(null);
  const sliderFocused = signal(false);
  const diffFiles = signal<FileChange[] | null>(null);
  const diffLoading = signal(false);
  const diffError = signal<string | null>(null);
  let boundId: string | null = null;
  let wasActive = false;
  let timer: ReturnType<typeof setInterval> | null = null;
  let unbindKeys: (() => void) | null = null;
  const signals = { timeline, loading, error, loadedFingerprint };
  const asked = createTimelineQuestionMatch({
    client: () => props.client,
    task: () => props.task,
    active: () => props.active,
  });

  function stopPlay(): void {
    playing.set(false);
    if (timer != null) {
      clearInterval(timer);
      timer = null;
    }
  }

  function reset(): void {
    stopPlay();
    timeline.set(null);
    error.set(null);
    loadedFingerprint.set(null);
    playhead.set(0);
    playClock.set(0);
    selectedIndex.set(null);
    diffFiles.set(null);
    diffLoading.set(false);
    diffError.set(null);
    speed.set(1);
  }

  function syncSelection(at: number): void {
    const data = timeline();
    if (data == null) {
      return;
    }
    selectedIndex.set(entryIndexAtPlayhead(data.entries, at));
  }

  function applyTaskTime(
    at: number,
    fromScrub: boolean,
    keepSelection: boolean,
  ): void {
    const data = timeline();
    if (data == null || data.from == null || data.to == null) {
      return;
    }
    const clamped = Math.min(data.to, Math.max(data.from, at));
    playhead.set(clamped);
    const map = buildPlayMap(data.from, data.to, data.entries);
    playClock.set(taskTimeToPlayTime(map, clamped));
    if (fromScrub) {
      stopPlay();
    }
    if (!keepSelection) {
      syncSelection(clamped);
    }
    diffFiles.set(null);
  }

  function tick(): void {
    const data = timeline();
    if (data == null || data.from == null || data.to == null) {
      stopPlay();
      return;
    }
    const map = buildPlayMap(data.from, data.to, data.entries);
    const nextClock = playClock() + PLAY_TICK_MS * speed();
    const duration = playMapDuration(map);
    if (nextClock >= duration) {
      playClock.set(duration);
      playhead.set(data.to);
      syncSelection(data.to);
      stopPlay();
      return;
    }
    playClock.set(nextClock);
    const at = playTimeToTaskTime(map, nextClock);
    playhead.set(at);
    syncSelection(at);
  }

  function startPlay(): void {
    const data = timeline();
    if (data == null || data.from == null || data.to == null) {
      return;
    }
    if (playhead() >= data.to) {
      applyTaskTime(data.from, false, false);
    }
    playing.set(true);
    if (timer != null) {
      clearInterval(timer);
    }
    timer = setInterval(tick, PLAY_TICK_MS);
  }

  function selectIndex(index: number): void {
    const data = timeline();
    const entry = data?.entries[index];
    if (entry == null) {
      return;
    }
    selectedIndex.set(index);
    applyTaskTime(entry.at, true, true);
  }

  function moveSelection(delta: -1 | 1): void {
    const data = timeline();
    if (data == null) {
      return;
    }
    const next = neighborEntryIndex(
      data.entries.length,
      selectedIndex(),
      delta,
    );
    if (next != null) {
      selectIndex(next);
    }
  }

  effect(() => {
    const active = props.active;
    const task = props.task;
    const print = props.fingerprint;
    // The load decides from these; reading them keeps the effect subscribed.
    loadedFingerprint();
    signals.timeline();
    // Writes land after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (!active) {
        stopPlay();
        wasActive = false;
        return;
      }
      if (boundId !== task.id) {
        reset();
        boundId = task.id;
      }
      if (loadedFingerprint() != null && loadedFingerprint() !== print) {
        loadedFingerprint.set(null);
      }
      const becameActive = !wasActive;
      wasActive = true;
      void loadTimelineIfNeeded(props.client, task, signals, {
        fingerprint: print,
        active: true,
        force: becameActive && loadedFingerprint() != null,
      });
    });
  });

  effect(() => {
    const data = timeline();
    if (data?.from != null && playhead() === 0) {
      const from = data.from;
      queueMicrotask(() => {
        playhead.set(from);
        syncSelection(from);
      });
    }
  });

  unbindKeys = keymap.bind({
    left: () => {
      if (props.active && !sliderFocused()) {
        moveSelection(-1);
      }
    },
    right: () => {
      if (props.active && !sliderFocused()) {
        moveSelection(1);
      }
    },
    space: () => {
      if (props.active && sliderFocused()) {
        if (playing()) {
          stopPlay();
        } else {
          startPlay();
        }
      }
    },
  }, { overFocused: true });
  cleanup(() => {
    stopPlay();
    unbindKeys?.();
  });

  function selectedEntry() {
    const data = timeline();
    const index = selectedIndex();
    if (data == null || index == null) {
      return undefined;
    }
    return data.entries[index];
  }

  async function showDiff(): Promise<void> {
    const entry = selectedEntry();
    if (entry == null || entry.target.kind !== "checkpoint") {
      return;
    }
    const files = await runCheckpointDiff(
      props.client,
      props.task,
      entry.target.checkpoint,
      { busy: diffLoading, error: diffError },
    );
    if (files != null) {
      diffFiles.set(files);
    }
  }

  function openAgent(): void {
    const entry = selectedEntry();
    if (entry == null || entry.target.kind !== "agent_event") {
      return;
    }
    props.onOpenAgent?.(entry.target.agent);
  }

  return (
    <TaskDetailTimeline
      loading={loading() && timeline() == null}
      error={error()}
      timeline={timeline()}
      replay={{
        playing: playing(),
        playhead: playhead(),
        speed: speed(),
        onTogglePlay: () => {
          if (playing()) {
            stopPlay();
          } else {
            startPlay();
          }
        },
        onScrub: (at) => applyTaskTime(at, true, false),
        onSpeed: (next) => speed.set(next),
        onSliderFocus: (focused) => sliderFocused.set(focused),
      }}
      selectedIndex={selectedIndex()}
      selectedQuestion={asked.questionFor(selectedEntry())}
      agents={props.agents}
      canOpenAgent={props.onOpenAgent != null}
      diffFiles={diffFiles()}
      diffLoading={diffLoading()}
      onRetry={() =>
        void loadTimelineIfNeeded(props.client, props.task, signals, {
          fingerprint: props.fingerprint,
          active: true,
          force: true,
        })
      }
      onSelect={selectIndex}
      onOpenAgent={openAgent}
      onShowDiff={() => void showDiff()}
    />
  );
}
