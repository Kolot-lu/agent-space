import { cleanup, effect, signal, untracked } from "nsh";
import {
  errorMessage,
  getAutonomy,
  listFeed,
  listReports,
  pauseAutonomy,
  resumeAutonomy,
  type DaemonClient,
} from "../../../api";
import type {
  AutonomyPolicy,
  AutonomyState,
  Event,
  FeedEntryDto,
  Project,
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

export type FeedAutonomySnapshot = {
  readonly policy: AutonomyPolicy;
  readonly state: AutonomyState;
  readonly tokensUsed: number;
  readonly minutesUsed: number;
};

/**
 * Project feed store: initial pages, live merge, load older, autonomy.
 */
export function createFeedController(options: {
  readonly client: () => DaemonClient;
  readonly project: () => Project;
}) {
  const entries = signal<FeedEntryDto[]>([]);
  const reports = signal<ReportDto[]>([]);
  const feedReady = signal(false);
  const feedError = signal<string | null>(null);
  const autonomy = signal<FeedAutonomySnapshot | null>(null);
  const autonomyError = signal<string | null>(null);
  const hasMore = signal(false);
  const loadingOlder = signal(false);
  const acting = signal(false);

  let generation = 0;
  let liveFeed: FeedEntryDto[] = [];
  let liveReports: ReportDto[] = [];

  async function loadAll(): Promise<void> {
    const gen = ++generation;
    const client = untracked(() => options.client());
    const project = untracked(() => options.project());
    feedError.set(null);
    autonomyError.set(null);
    feedReady.set(false);
    liveFeed = [];
    liveReports = [];
    try {
      const [feedPage, reportPage, snap] = await Promise.all([
        listFeed(client, project.id, undefined, FEED_PAGE_SIZE),
        listReports(client, project.id, undefined, FEED_PAGE_SIZE),
        getAutonomy(client, project.id),
      ]);
      if (gen !== generation) {
        return;
      }
      entries.set(sortFeedByTime(mergeById(feedPage, liveFeed)));
      reports.set(mergeById(reportPage, liveReports));
      hasMore.set(pageHasMore(feedPage.length));
      autonomy.set(snap);
      feedReady.set(true);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      feedError.set(errorMessage(err));
      autonomyError.set(errorMessage(err));
      feedReady.set(true);
    }
  }

  async function reloadAutonomy(): Promise<void> {
    const gen = generation;
    const client = untracked(() => options.client());
    const project = untracked(() => options.project());
    try {
      const snap = await getAutonomy(client, project.id);
      if (gen !== generation) {
        return;
      }
      autonomy.set(snap);
      autonomyError.set(null);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      autonomyError.set(errorMessage(err));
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

  async function runAutonomy(action: typeof pauseAutonomy): Promise<void> {
    acting.set(true);
    autonomyError.set(null);
    try {
      await action(
        untracked(() => options.client()),
        untracked(() => options.project()).id,
      );
    } catch (err) {
      autonomyError.set(errorMessage(err));
    } finally {
      acting.set(false);
    }
  }

  async function pause(): Promise<void> {
    await runAutonomy(pauseAutonomy);
  }

  async function resume(): Promise<void> {
    await runAutonomy(resumeAutonomy);
  }

  function applyEvent(event: Event): void {
    const projectId = untracked(() => options.project()).id;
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
      return;
    }
    if (event.type === "autonomy_changed" && event.project === projectId) {
      void reloadAutonomy();
    }
  }

  effect(() => {
    options.project().id;
    const client = options.client();
    entries.set([]);
    reports.set([]);
    autonomy.set(null);
    hasMore.set(false);
    void loadAll();
    const unsubscribe = client.subscribe(applyEvent);
    cleanup(() => {
      generation += 1;
      unsubscribe();
    });
  });

  return {
    entries,
    reports,
    feedReady,
    feedError,
    autonomy,
    autonomyError,
    hasMore,
    loadingOlder,
    acting,
    loadAll,
    loadOlder,
    pause,
    resume,
  };
}

export type FeedController = ReturnType<typeof createFeedController>;
