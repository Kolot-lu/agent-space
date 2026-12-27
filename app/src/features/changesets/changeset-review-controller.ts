import { computed, effect, signal, untracked } from "nsh";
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
import { bindChangesetReload, createLoadGate, settleLoad } from "./changeset-load";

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
  const gate = createLoadGate();

  async function load(): Promise<void> {
    await settleLoad(
      gate,
      loading,
      error,
      () =>
        getChangeset(
          untracked(() => options.client()),
          untracked(() => options.project()),
          untracked(() => options.changeset()),
        ),
      (next) => sheet.set(next),
    );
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

  // By value: a saved project must not read the changeset again.
  const shownProject = computed(options.project);
  const shownChangeset = computed(options.changeset);
  const shownClient = computed(options.client);
  effect(() => {
    shownProject();
    shownChangeset();
    const client = shownClient();
    void load();
    bindChangesetReload(
      client,
      () => options.project(),
      () => {
        void load();
      },
      gate,
      () => options.changeset(),
    );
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
