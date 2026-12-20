import type {
  EmbedderState,
  Event,
  KindCount,
  MemoryHit,
  MemoryKind,
  MemoryRecordId,
  MemoryRecordView,
  MemorySearchView,
  MemoryStatus,
  ProjectId,
  RecordStatus,
  RecordVersion,
  SearchKind,
  SearchMode,
  SemanticModelInfo,
  SemanticSearchStatus,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  KindCount,
  MemoryHit,
  MemoryKind,
  MemoryRecordId,
  MemoryRecordView,
  MemorySearchView,
  RecordStatus,
  RecordVersion,
  SearchKind,
  SearchMode,
};

/**
 * Size and health of a project's memory (`memory_status`).
 */
export async function getMemoryStatus(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<MemoryStatus> {
  const outcome = await client.request({
    type: "memory_status",
    project_id: projectId,
  });
  return expectOutput(outcome, "memory_status", "memory_status").status;
}

/**
 * Device-wide semantic-search switch (`get_semantic_search`).
 */
export async function getSemanticSearch(
  client: DaemonClient,
): Promise<SemanticSearchStatus> {
  const outcome = await client.request({ type: "get_semantic_search" });
  return expectOutput(outcome, "semantic_search", "get_semantic_search").status;
}

/**
 * Turns semantic search on or off (`set_semantic_search`).
 */
export async function setSemanticSearch(
  client: DaemonClient,
  enabled: boolean,
): Promise<SemanticSearchStatus> {
  const outcome = await client.request({
    type: "set_semantic_search",
    enabled,
  });
  return expectOutput(outcome, "semantic_search", "set_semantic_search").status;
}

export type MemoryIndexProgressHandler = (progress: {
  readonly project: ProjectId;
  readonly embedded: number;
  readonly total: number;
}) => void;

export type MemoryChangedHandler = (project: ProjectId) => void;

export type SemanticSearchChangedHandler = (
  status: SemanticSearchStatus,
) => void;

/**
 * Subscribes to `memory_index_progress`. Returns an unsubscribe function.
 */
export function onMemoryIndexProgress(
  client: DaemonClient,
  handler: MemoryIndexProgressHandler,
): () => void {
  return subscribe(client, (event) => {
    if (event.type === "memory_index_progress") {
      handler({
        project: event.project,
        embedded: event.embedded,
        total: event.total,
      });
    }
  });
}

/**
 * Subscribes to `memory_changed`. Returns an unsubscribe function.
 */
export function onMemoryChanged(
  client: DaemonClient,
  handler: MemoryChangedHandler,
): () => void {
  return subscribe(client, (event) => {
    if (event.type === "memory_changed") {
      handler(event.project);
    }
  });
}

/**
 * Subscribes to `semantic_search_changed`.
 */
export function onSemanticSearchChanged(
  client: DaemonClient,
  handler: SemanticSearchChangedHandler,
): () => void {
  return subscribe(client, (event) => {
    if (event.type === "semantic_search_changed") {
      handler(event.status);
    }
  });
}

/** Reads model files from a switch snapshot when it is loaded. */
export function modelInfoOf(
  status: SemanticSearchStatus | null,
): SemanticModelInfo | null {
  return status?.model ?? null;
}

/** True when the embedder is switched off. */
export function isEmbedderOff(embedder: EmbedderState): boolean {
  return embedder.state === "disabled";
}

function subscribe(
  client: DaemonClient,
  handler: (event: Event) => void,
): () => void {
  if (typeof client.subscribe !== "function") {
    return () => undefined;
  }
  return client.subscribe(handler);
}

/**
 * Ranked mixed search (`search_memory`). Empty query browses live records.
 */
export async function searchMemory(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly query: string;
    readonly kinds: readonly SearchKind[];
    readonly limit?: number;
  },
): Promise<MemorySearchView> {
  const outcome = await client.request({
    type: "search_memory",
    project_id: params.projectId,
    query: params.query,
    kinds: [...params.kinds],
    ...(params.limit != null ? { limit: params.limit } : {}),
  });
  return expectOutput(outcome, "memory_search", "search_memory").results;
}

/** Loads one record with history (`get_memory_record`). */
export async function getMemoryRecord(
  client: DaemonClient,
  projectId: ProjectId,
  recordId: MemoryRecordId,
): Promise<MemoryRecordView> {
  const outcome = await client.request({
    type: "get_memory_record",
    project_id: projectId,
    record_id: recordId,
  });
  return expectOutput(outcome, "memory_record", "get_memory_record").record;
}

/** Writes a new record (`remember_memory_record`). */
export async function rememberMemoryRecord(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly kind: MemoryKind;
    readonly title: string;
    readonly body: string;
    readonly tags: readonly string[];
  },
): Promise<MemoryRecordView> {
  const outcome = await client.request({
    type: "remember_memory_record",
    project_id: params.projectId,
    kind: params.kind,
    title: params.title,
    body: params.body,
    tags: [...params.tags],
  });
  return expectOutput(outcome, "memory_record", "remember_memory_record").record;
}

/** Replaces a record body (`supersede_memory_record`). */
export async function supersedeMemoryRecord(
  client: DaemonClient,
  projectId: ProjectId,
  recordId: MemoryRecordId,
  body: string,
): Promise<MemoryRecordView> {
  const outcome = await client.request({
    type: "supersede_memory_record",
    project_id: projectId,
    record_id: recordId,
    body,
  });
  return expectOutput(outcome, "memory_record", "supersede_memory_record")
    .record;
}

/** Retires a live record (`retire_memory_record`). */
export async function retireMemoryRecord(
  client: DaemonClient,
  projectId: ProjectId,
  recordId: MemoryRecordId,
): Promise<MemoryRecordView> {
  const outcome = await client.request({
    type: "retire_memory_record",
    project_id: projectId,
    record_id: recordId,
  });
  return expectOutput(outcome, "memory_record", "retire_memory_record").record;
}
