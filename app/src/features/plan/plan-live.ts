export const NEW_MARK_MS = 10_000;
export const LIVE_BANNER_MS = 10_000;

export type LiveMarks = {
  readonly newUntil: ReadonlyMap<string, number>;
  readonly lastAddedAt: number | null;
  readonly newestTitle: string | null;
};

export function emptyLiveMarks(): LiveMarks {
  return { newUntil: new Map(), lastAddedAt: null, newestTitle: null };
}

/** Marks ids that were not in `previous` as New until `now + NEW_MARK_MS`. */
export function noteArrivals(
  previous: ReadonlySet<string>,
  current: readonly { readonly id: string; readonly title: string }[],
  now: number,
  prior: LiveMarks,
): LiveMarks {
  if (previous.size === 0) {
    return prior;
  }
  const next = new Map(prior.newUntil);
  let lastAddedAt = prior.lastAddedAt;
  let newestTitle = prior.newestTitle;
  for (const node of current) {
    if (previous.has(node.id)) {
      continue;
    }
    next.set(node.id, now + NEW_MARK_MS);
    lastAddedAt = now;
    newestTitle = node.title;
  }
  return { newUntil: next, lastAddedAt, newestTitle };
}

export function activeNewIds(marks: LiveMarks, now: number): Set<string> {
  const ids = new Set<string>();
  for (const [id, until] of marks.newUntil) {
    if (until > now) {
      ids.add(id);
    }
  }
  return ids;
}

export function liveBannerVisible(marks: LiveMarks, now: number): boolean {
  return marks.lastAddedAt != null && now - marks.lastAddedAt < LIVE_BANNER_MS;
}

export function liveBannerText(
  nodeCount: number,
  newestTitle: string | null,
): string {
  const adding = newestTitle != null ? ` · adding ${newestTitle}` : "";
  return `Coordinator is building the plan · ${nodeCount} nodes so far${adding}`;
}
