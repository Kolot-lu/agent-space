import { cleanup, computed, effect, signal, untracked } from "nsh";
import {
  createLastRead,
  errorMessage,
  listFeed,
  listReports,
  type DaemonClient,
} from "../../../api";
import type {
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

type History = { entries: FeedEntryDto[]; reports: ReportDto[]; hasMore: boolean };

const lastHistory = createLastRead<History>();

/**
 * Project feed store: initial pages, live merge, load older.
 */
export function createFeedController(options: {
  readonly client: () => DaemonClient;
  readonly project: () => Project;
}) {
  const entries = signal<FeedEntryDto[]>([]);
  const reports = signal<ReportDto[]>([]);
  const feedReady = signal(false);
  /** The history of this project was read successfully at least once. */
  const loaded = signal(false);
  const feedError = signal<string | null>(null);
  const hasMore = signal(false);
  const loadingOlder = signal(false);

  let generation = 0;
  let liveFeed: FeedEntryDto[] = [];
  let liveReports: ReportDto[] = [];

  /** `keep` adds to what is shown, after a lost link came back. */
  async function loadAll(keep = false): Promise<void> {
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
      const before = keep ? untracked(() => entries()) : [];
      const reportsBefore = keep ? untracked(() => reports()) : [];
      entries.set(sortFeedByTime(mergeById(mergeById(before, feedPage), liveFeed)));
      reports.set(mergeById(mergeById(reportsBefore, reportPage), liveReports));
      if (before.length <= feedPage.length) {
        hasMore.set(pageHasMore(feedPage.length));
      }
      loaded.set(true);
      feedReady.set(true);
    } catch (err) {
      if (gen !== generation) {
        return;
      }
      feedError.set(errorMessage(err));
      feedReady.set(true);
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
    if (loaded()) {
      const history = { entries: entries(), reports: reports(), hasMore: hasMore() };
      lastHistory.set(untracked(() => options.client()), untracked(projectId), history);
    }
  });

  effect(() => {
    const id = projectId();
    const client = options.client();
    let stale = false;
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (stale) {
        return;
      }
      // What was read before stays on screen until the daemon answers again.
      const read = lastHistory.get(client, id);
      loaded.set(read != null);
      entries.set(read?.entries ?? []);
      reports.set(read?.reports ?? []);
      hasMore.set(read?.hasMore ?? false);
      void loadAll();
    });
    const unsubscribe = client.subscribe(applyEvent);
    cleanup(() => {
      stale = true;
      generation += 1;
      unsubscribe();
    });
  });

  return {
    entries,
    reports,
    feedReady,
    loaded,
    feedError,
    hasMore,
    loadingOlder,
    loadAll,
    loadOlder,
  };
}

export type FeedController = ReturnType<typeof createFeedController>;
