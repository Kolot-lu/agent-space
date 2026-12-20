import type {
  MemoryHit,
  MemoryKind,
  MemoryRecordView,
  MemorySearchView,
  SearchKind,
} from "../src/api";
import {
  recordHit,
  sampleIndexHits,
} from "./memory-records-sample";
import type { MemoryFakeState } from "./memory-fake-daemon";

export function liveRecord(
  state: MemoryFakeState,
  id: string,
): MemoryRecordView | null {
  return (
    state.records.find((item) => item.id === id && item.status === "active") ??
    null
  );
}

export function searchView(
  state: MemoryFakeState,
  query: string,
  kinds: readonly SearchKind[],
): MemorySearchView {
  const needle = query.trim().toLowerCase();
  const browsing = needle === "";
  const recordHits: MemoryHit[] = state.records
    .filter((item) => item.status === "active")
    .filter((item) =>
      browsing
        ? true
        : `${item.title} ${item.body} ${item.path ?? ""}`
            .toLowerCase()
            .includes(needle),
    )
    .sort((a, b) => b.created_at - a.created_at)
    .map((item, index) =>
      recordHit(item, browsing ? undefined : 0.9 - index * 0.05),
    );
  const indexHits: MemoryHit[] = browsing
    ? []
    : sampleIndexHits()
        .filter((hit) => hit.haystack.toLowerCase().includes(needle))
        .map((hit): MemoryHit => ({
          kind: hit.kind,
          title: hit.title,
          snippet: hit.snippet,
          ...(hit.path != null && hit.path !== "" ? { path: hit.path } : {}),
          ...(hit.score != null ? { score: hit.score } : {}),
        }));
  const all = [...recordHits, ...indexHits];
  const ranked = browsing
    ? all
    : [...all].sort((left, right) => (right.score ?? 0) - (left.score ?? 0));
  const hits =
    kinds.length === 0
      ? ranked
      : ranked.filter((hit) => kinds.includes(hit.kind));
  return {
    mode: browsing ? "keyword_only" : "hybrid",
    hits,
    counts: countKinds(all),
  };
}

export function newRecord(input: {
  readonly id: string;
  readonly kind: MemoryKind;
  readonly title: string;
  readonly body: string;
  readonly tags: readonly string[];
}): MemoryRecordView {
  const createdAt = Date.now();
  return {
    id: input.id,
    kind: input.kind,
    title: input.title,
    body: input.body,
    tags: [...input.tags],
    status: "active",
    author: { type: "user" },
    created_at: createdAt,
    history: [
      {
        id: input.id,
        body: input.body,
        author: { type: "user" },
        created_at: createdAt,
        status: "active",
      },
    ],
  };
}

export function supersedeRecord(
  current: MemoryRecordView,
  body: string,
  nextId: string,
): MemoryRecordView {
  const createdAt = Date.now();
  const previous = current.history.map((item, index) =>
    index === 0 ? { ...item, status: "superseded" as const } : item,
  );
  return {
    ...current,
    id: nextId,
    body,
    author: { type: "user" },
    created_at: createdAt,
    history: [
      {
        id: nextId,
        body,
        author: { type: "user" },
        created_at: createdAt,
        status: "active",
      },
      ...previous,
    ],
  };
}

function countKinds(hits: readonly MemoryHit[]) {
  const kinds: SearchKind[] = [
    "decision",
    "contract",
    "fact",
    "known_issue",
    "learning",
    "rule",
    "symbol",
    "summary",
    "plan",
  ];
  return kinds.map((kind) => ({
    kind,
    count: hits.filter((hit) => hit.kind === kind).length,
  }));
}
