import type {
  MemoryHit,
  MemoryKind,
  MemoryRecordView,
  RecordVersion,
  SearchKind,
} from "../src/api";
import type { Sender } from "../src/generated";
import { SAMPLE_NOW_MS } from "./memory-sample";

export const COORDINATOR_ID = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
export const BACKEND_ID = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
export const TESTS_ID = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";

const COORDINATOR: Sender = { type: "agent", id: COORDINATOR_ID };
const BACKEND: Sender = { type: "agent", id: BACKEND_ID };
const TESTS: Sender = { type: "agent", id: TESTS_ID };
const USER: Sender = { type: "user" };

const DAY = 86_400_000;

export const SAMPLE_D9_ID = "rec-d9";
export const SAMPLE_D4_ID = "rec-d4";
export const SAMPLE_I3_ID = "rec-i3";
export const SAMPLE_F12_ID = "rec-f12";
export const SAMPLE_D7_ID = "rec-d7";

function version(
  id: string,
  body: string,
  author: Sender,
  createdAt: number,
  status: RecordVersion["status"],
): RecordVersion {
  return { id, body, author, created_at: createdAt, status };
}

function record(input: {
  readonly id: string;
  readonly kind: MemoryKind;
  readonly title: string;
  readonly body: string;
  readonly author: Sender;
  readonly createdAt: number;
  readonly path: string;
  readonly history: readonly RecordVersion[];
  readonly tags?: readonly string[];
}): MemoryRecordView {
  return {
    id: input.id,
    kind: input.kind,
    title: input.title,
    body: input.body,
    tags: [...(input.tags ?? [])],
    status: "active",
    author: input.author,
    created_at: input.createdAt,
    path: input.path,
    history: [...input.history],
  };
}

const D9_BODY =
  "Clients send an Idempotency-Key header on POST /orders. The server stores the first response for 24 hours and replays it for repeats with the same key and body; a different body returns 409.";
const D4_BODY = "Generate a UUID per request on the server; no client key.";

/** Live sample records used by Memory search tests. */
export function sampleMemoryRecords(): MemoryRecordView[] {
  const d9At = SAMPLE_NOW_MS - 2 * DAY;
  const d4At = SAMPLE_NOW_MS - 4 * DAY;
  return [
    record({
      id: SAMPLE_D9_ID,
      kind: "decision",
      title: "D-9 Idempotency keys on POST /orders",
      body: D9_BODY,
      author: COORDINATOR,
      createdAt: d9At,
      path: "memory/decisions/D-9.md",
      history: [
        version(SAMPLE_D9_ID, D9_BODY, COORDINATOR, d9At, "active"),
        version(SAMPLE_D4_ID, D4_BODY, COORDINATOR, d4At, "superseded"),
      ],
    }),
    record({
      id: SAMPLE_I3_ID,
      kind: "known_issue",
      title: "I-3 Dev seed duplicates orders on retry",
      body: "scripts/seed.ts retries failed inserts without an Idempotency-Key, so dev data contains duplicate orders. Use fixtures per test until fixed.",
      author: TESTS,
      createdAt: SAMPLE_NOW_MS - 3_600_000,
      path: "memory/issues/I-3.md",
      history: [
        version(
          SAMPLE_I3_ID,
          "scripts/seed.ts retries failed inserts without an Idempotency-Key, so dev data contains duplicate orders. Use fixtures per test until fixed.",
          TESTS,
          SAMPLE_NOW_MS - 3_600_000,
          "active",
        ),
      ],
    }),
    record({
      id: SAMPLE_F12_ID,
      kind: "fact",
      title: "Stripe retries webhooks for up to 3 days",
      body: "Stripe retries failed webhook deliveries for up to 3 days with exponential backoff, so webhook handlers must be idempotent by event id.",
      author: COORDINATOR,
      createdAt: SAMPLE_NOW_MS - DAY,
      path: "memory/facts/F-12.md",
      history: [
        version(
          SAMPLE_F12_ID,
          "Stripe retries failed webhook deliveries for up to 3 days with exponential backoff, so webhook handlers must be idempotent by event id.",
          COORDINATOR,
          SAMPLE_NOW_MS - DAY,
          "active",
        ),
      ],
    }),
    record({
      id: SAMPLE_D7_ID,
      kind: "decision",
      title: "D-7 Money as integer cents",
      body: "All amounts are stored and sent as i64 minor units plus an ISO 4217 currency code. No floats anywhere in the money path.",
      author: USER,
      createdAt: SAMPLE_NOW_MS - 3 * DAY,
      path: "memory/decisions/D-7.md",
      history: [
        version(
          SAMPLE_D7_ID,
          "All amounts are stored and sent as i64 minor units plus an ISO 4217 currency code. No floats anywhere in the money path.",
          USER,
          SAMPLE_NOW_MS - 3 * DAY,
          "active",
        ),
      ],
    }),
  ];
}

export type SampleIndexHit = MemoryHit & {
  readonly haystack: string;
};

/** Derived hits that have no record id. */
export function sampleIndexHits(): SampleIndexHit[] {
  return [
    {
      kind: "symbol",
      title: "fn check_idempotency_key",
      snippet: "Looks up a stored response by key and request hash.",
      path: "crates/orders/src/api/create.rs:42",
      score: 0.88,
      haystack: "idempotency check_idempotency_key",
    },
    {
      kind: "summary",
      title: "orders crate",
      snippet:
        "Order model, REST handlers, idempotency store and validation. Depends on catalog for prices.",
      path: "crates/orders/SUMMARY.md",
      score: 0.74,
      haystack: "orders crate idempotency",
    },
    {
      kind: "symbol",
      title: "struct IdempotencyRecord",
      snippet: "Row in idempotency_keys: key, body hash, status, response.",
      path: "crates/orders/src/model.rs:88",
      score: 0.66,
      haystack: "idempotency IdempotencyRecord",
    },
    {
      kind: "plan",
      title: "Login form",
      snippet: "Collect credentials and start a session.",
      path: "app/src/features/login",
      score: 0.61,
      haystack: "login form plan node",
    },
  ];
}

export function recordHit(item: MemoryRecordView, score?: number): MemoryHit {
  const supersedes =
    item.history.length > 1 ? item.history[1]?.body : undefined;
  return {
    kind: item.kind,
    record_id: item.id,
    title: item.title,
    snippet: item.body,
    ...(item.path != null && item.path !== "" ? { path: item.path } : {}),
    ...(score != null ? { score } : {}),
    ...(item.id === SAMPLE_D9_ID
      ? { supersedes_title: "D-4" }
      : supersedes != null
        ? { supersedes_title: "earlier version" }
        : {}),
  };
}

export function kindOfRecord(kind: MemoryKind): SearchKind {
  return kind;
}
