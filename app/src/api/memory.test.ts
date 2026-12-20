import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import {
  getMemoryRecord,
  getMemoryStatus,
  getSemanticSearch,
  rememberMemoryRecord,
  retireMemoryRecord,
  searchMemory,
  setSemanticSearch,
  supersedeMemoryRecord,
} from "./memory";
import type { MemoryRecordView } from "../generated";
import { SAMPLE_PROJECT_ID } from "./sample-project";

const MODEL = {
  name: "EmbeddingGemma 300M",
  download_bytes: 1_256_483_589,
  location: "/tmp/kas-models",
  disk_free_bytes: 61 * 1024 * 1024 * 1024,
};

test("memory_status and semantic-search commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const statusPending = getMemoryStatus(client, SAMPLE_PROJECT_ID);
  const statusCommand = await exchange(socket, statusPending, {
    status: "success",
    output: {
      type: "memory_status",
      status: {
        files: 3,
        symbols: 4,
        records: 1,
        vectors_embedded: 0,
        vectors_total: 2,
        embedder: { state: "disabled" },
      },
    },
  });
  expect(statusCommand).toEqual({
    type: "memory_status",
    project_id: SAMPLE_PROJECT_ID,
  });

  const getPending = getSemanticSearch(client);
  const getCommand = await exchange(socket, getPending, {
    status: "success",
    output: {
      type: "semantic_search",
      status: {
        enabled: false,
        embedder: { state: "disabled" },
        model: MODEL,
      },
    },
  });
  expect(getCommand).toEqual({ type: "get_semantic_search" });

  const setPending = setSemanticSearch(client, true);
  const setCommand = await exchange(socket, setPending, {
    status: "success",
    output: {
      type: "semantic_search",
      status: {
        enabled: true,
        embedder: { state: "not_downloaded" },
        model: MODEL,
      },
    },
  });
  expect(setCommand).toEqual({ type: "set_semantic_search", enabled: true });
});

test("memory record commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const searchPending = searchMemory(client, {
    projectId: SAMPLE_PROJECT_ID,
    query: "idempotency",
    kinds: ["decision"],
  });
  const searchCommand = await exchange(socket, searchPending, {
    status: "success",
    output: {
      type: "memory_search",
      results: { mode: "hybrid", hits: [], counts: [] },
    },
  });
  expect(searchCommand).toEqual({
    type: "search_memory",
    project_id: SAMPLE_PROJECT_ID,
    query: "idempotency",
    kinds: ["decision"],
  });

  const record: MemoryRecordView = {
    id: "rec-1",
    kind: "decision",
    title: "D-9",
    body: "Use a key.",
    tags: [],
    status: "active",
    author: { type: "user" },
    created_at: 1,
    history: [],
  };
  const getPending = getMemoryRecord(client, SAMPLE_PROJECT_ID, "rec-1");
  const getCommand = await exchange(socket, getPending, {
    status: "success",
    output: { type: "memory_record", record },
  });
  expect(getCommand).toEqual({
    type: "get_memory_record",
    project_id: SAMPLE_PROJECT_ID,
    record_id: "rec-1",
  });

  const rememberPending = rememberMemoryRecord(client, {
    projectId: SAMPLE_PROJECT_ID,
    kind: "fact",
    title: "Stripe",
    body: "Retries.",
    tags: ["billing"],
  });
  const rememberCommand = await exchange(socket, rememberPending, {
    status: "success",
    output: { type: "memory_record", record },
  });
  expect(rememberCommand).toEqual({
    type: "remember_memory_record",
    project_id: SAMPLE_PROJECT_ID,
    kind: "fact",
    title: "Stripe",
    body: "Retries.",
    tags: ["billing"],
  });

  const supersedePending = supersedeMemoryRecord(
    client,
    SAMPLE_PROJECT_ID,
    "rec-1",
    "Updated.",
  );
  const supersedeCommand = await exchange(socket, supersedePending, {
    status: "success",
    output: { type: "memory_record", record },
  });
  expect(supersedeCommand).toEqual({
    type: "supersede_memory_record",
    project_id: SAMPLE_PROJECT_ID,
    record_id: "rec-1",
    body: "Updated.",
  });

  const retirePending = retireMemoryRecord(client, SAMPLE_PROJECT_ID, "rec-1");
  const retireCommand = await exchange(socket, retirePending, {
    status: "success",
    output: { type: "memory_record", record },
  });
  expect(retireCommand).toEqual({
    type: "retire_memory_record",
    project_id: SAMPLE_PROJECT_ID,
    record_id: "rec-1",
  });
});
