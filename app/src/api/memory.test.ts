import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import {
  getMemoryStatus,
  getSemanticSearch,
  setSemanticSearch,
} from "./memory";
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
