import { cleanup, computed, effect, signal, untracked } from "nsh";
import {
  errorMessage,
  listFeed,
  listQuestions,
  listReports,
  type DaemonClient,
} from "../../../api";
import type {
  Event,
  FeedEntryDto,
  Project,
  QuestionDto,
  ReportDto,
} from "../../../generated";
import {
  FEED_PAGE_SIZE,
  mergeById,
  oldestFeedId,
  pageHasMore,
  sortFeedByTime,
  upsertById,
} from "./feed-helpers";

const QUESTIONS_PAGE_SIZE = 50;

/**
 * Project feed store: initial pages, live merge, load older, open questions.
 */
export function createFeedController(options: {
  readonly client: () => DaemonClient;
  readonly project: () => Project;
}) {
  const entries = signal<FeedEntryDto[]>([]);
  const reports = signal<ReportDto[]>([]);
  const questions = signal<QuestionDto[]>([]);
  const feedReady = signal(false);
  const feedError = signal<string | null>(null);
  const hasMore = signal(false);
  const loadingOlder = signal(false);

  let generation = 0;
  let questionTick = 0;
  let liveFeed: FeedEntryDto[] = [];
  let liveReports: ReportDto[] = [];

  async function loadAll(): Promise<void> {
    const gen = ++generation;
    const client = untracked(() => options.client());
    const project = untracked(() => options.project());
    feedError.set(null);
    feedReady.set(false);
    liveFeed = [];
    liveReports = [];
    try {
      const [feedPage, reportPage] = await Promise.all([
        listFeed(client, project.id, undefined, FEED_PAGE_SIZE),
        listReports(client, project.id, undefined, FEED_PAGE_SIZE),
      ]);
      if (gen !== generation) {
        return;
      }
      entries.set(sortFeedByTime(mergeById(feedPage, liveFeed)));
      reports.set(mergeById(reportPage, liveReports));
      hasMore.set(pageHasMore(feedPage.length));
      feedReady.set(true);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      feedError.set(errorMessage(err));
      feedReady.set(true);
    }
    void loadQuestions();
  }

  async function loadQuestions(): Promise<void> {
    const tick = ++questionTick;
    try {
      const rows = await listQuestions(
        untracked(() => options.client()),
        untracked(() => options.project()).id,
        true,
        QUESTIONS_PAGE_SIZE,
      );
      if (tick === questionTick) {
        questions.set(rows);
      }
    } catch {
      if (tick === questionTick) {
        questions.set([]);
      }
    }
  }

  async function loadOlder(): Promise<void> {
    if (loadingOlder() || !hasMore()) {
      return;
    }
    const before = oldestFeedId(untracked(() => entries()));
    if (before == null) {
      return;
    }
    loadingOlder.set(true);
    feedError.set(null);
    const gen = generation;
    try {
      const page = await listFeed(
        untracked(() => options.client()),
        untracked(() => options.project()).id,
        before,
        FEED_PAGE_SIZE,
      );
      if (gen !== generation) {
        return;
      }
      entries.set(sortFeedByTime(mergeById(untracked(() => entries()), page)));
      hasMore.set(pageHasMore(page.length));
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      feedError.set(errorMessage(err));
    } finally {
      if (gen === generation) {
        loadingOlder.set(false);
      }
    }
  }

  function applyEvent(event: Event): void {
    const projectId = untracked(() => options.project()).id;
    if (event.type === "question_changed") {
      if (event.project === projectId) {
        void loadQuestions();
      }
      return;
    }
    if (event.type === "feed_appended") {
      if (event.entry.project !== projectId) {
        return;
      }
      if (!untracked(() => feedReady())) {
        liveFeed = upsertById(liveFeed, event.entry);
        return;
      }
      entries.set(
        sortFeedByTime(upsertById(untracked(() => entries()), event.entry)),
      );
      return;
    }
    if (event.type === "report_created") {
      if (event.report.project !== projectId) {
        return;
      }
      if (!untracked(() => feedReady())) {
        liveReports = upsertById(liveReports, event.report);
        return;
      }
      reports.set(upsertById(untracked(() => reports()), event.report));
    }
  }

  // The id only: a saved or reloaded project is a new object with the same feed.
  const projectId = computed(() => options.project().id);

  effect(() => {
    projectId();
    const client = options.client();
    let stale = false;
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (stale) {
        return;
      }
      entries.set([]);
      reports.set([]);
      questions.set([]);
      hasMore.set(false);
      void loadAll();
    });
    const unsubscribe = client.subscribe(applyEvent);
    cleanup(() => {
      stale = true;
      generation += 1;
      questionTick += 1;
      unsubscribe();
    });
  });

  return {
    entries,
    reports,
    questions,
    feedReady,
    feedError,
    hasMore,
    loadingOlder,
    loadAll,
    loadOlder,
  };
}

export type FeedController = ReturnType<typeof createFeedController>;
