import { cleanup, effect, signal, untracked } from "nsh";
import {
  approveChange,
  errorMessage,
  getChangeset,
  rejectChange,
  retryChange,
  sendToCoordinator,
  undoChange,
  type DaemonClient,
} from "../../api";
import type { ChangesetDto, ChangesetId, ProjectId } from "../../generated";

export type ReviewController = ReturnType<typeof createReviewController>;

/**
 * Loads one changeset, reloads on `changeset_changed`, and runs review actions.
 */
export function createReviewController(options: {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
  readonly changeset: () => ChangesetId;
}) {
  const sheet = signal<ChangesetDto | null>(null);
  const loading = signal(true);
  const acting = signal(false);
  const error = signal<string | null>(null);
  const askOpen = signal(false);
  const askDraft = signal("");
  let generation = 0;

  async function load(): Promise<void> {
    const gen = ++generation;
    loading.set(true);
    error.set(null);
    try {
      const next = await getChangeset(
        untracked(() => options.client()),
        untracked(() => options.project()),
        untracked(() => options.changeset()),
      );
      if (gen !== generation) {
        return;
      }
      sheet.set(next);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      error.set(errorMessage(err));
    } finally {
      if (gen === generation) {
        loading.set(false);
      }
    }
  }

  async function run(task: () => Promise<ChangesetDto>): Promise<void> {
    acting.set(true);
    error.set(null);
    try {
      sheet.set(await task());
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      acting.set(false);
    }
  }

  function approve(index?: number): Promise<void> {
    return run(() =>
      approveChange(
        options.client(),
        options.project(),
        options.changeset(),
        index,
      ),
    );
  }

  function reject(index: number): Promise<void> {
    return run(() =>
      rejectChange(
        options.client(),
        options.project(),
        options.changeset(),
        index,
      ),
    );
  }

  function undo(index: number): Promise<void> {
    return run(() =>
      undoChange(
        options.client(),
        options.project(),
        options.changeset(),
        index,
      ),
    );
  }

  function retry(index: number): Promise<void> {
    return run(() =>
      retryChange(
        options.client(),
        options.project(),
        options.changeset(),
        index,
      ),
    );
  }

  async function sendAsk(): Promise<void> {
    const text = askDraft().trim();
    if (text === "") {
      error.set("Enter a message for the coordinator.");
      return;
    }
    acting.set(true);
    error.set(null);
    try {
      await sendToCoordinator(options.client(), options.project(), text);
      askOpen.set(false);
      askDraft.set("");
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      acting.set(false);
    }
  }

  function openAsk(): void {
    const reason = sheet()?.reason ?? "this settings proposal";
    askDraft.set(`Please change ${reason}`);
    askOpen.set(true);
  }

  effect(() => {
    options.project();
    options.changeset();
    const client = options.client();
    void load();
    const unsubscribe = client.subscribe((event) => {
      if (
        event.type === "changeset_changed" &&
        event.project === untracked(() => options.project()) &&
        event.changeset === untracked(() => options.changeset())
      ) {
        void load();
      }
    });
    cleanup(() => {
      generation += 1;
      unsubscribe();
    });
  });

  return {
    sheet,
    loading,
    acting,
    error,
    askOpen,
    askDraft,
    load,
    approve,
    reject,
    undo,
    retry,
    openAsk,
    sendAsk,
  };
}
