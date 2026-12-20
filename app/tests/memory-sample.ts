import type {
  BackgroundGate,
  EmbedderState,
  MemoryStatus,
  SemanticModelInfo,
  SemanticSearchStatus,
} from "../src/generated";
import { SAMPLE_PROJECT_ID } from "../src/api/sample-project";

export const SAMPLE_NOW_MS = Date.parse("2026-12-20T12:04:00Z");
export const SAMPLE_INDEXED_AT = SAMPLE_NOW_MS - 4 * 60_000;

const GB = 1024 * 1024 * 1024;

/** Protocol fixture size for EmbeddingGemma 300M (`download_bytes`). */
export const SAMPLE_DOWNLOAD_BYTES = 1_256_483_589;
export const SAMPLE_DOWNLOAD_DONE = Math.round(SAMPLE_DOWNLOAD_BYTES * 0.51);
export const SAMPLE_DOWNLOAD_NEXT = Math.round(SAMPLE_DOWNLOAD_BYTES * 0.62);

export const SAMPLE_MODEL: SemanticModelInfo = {
  name: "EmbeddingGemma 300M",
  download_bytes: SAMPLE_DOWNLOAD_BYTES,
  location: "/tmp/kas-models",
  disk_free_bytes: 61 * GB,
};

export function sampleDownloading(
  done: number = SAMPLE_DOWNLOAD_DONE,
): Extract<EmbedderState, { state: "downloading" }> {
  return { state: "downloading", done, total: SAMPLE_DOWNLOAD_BYTES };
}

export const GATE_BATTERY: BackgroundGate = {
  state: "paused",
  reason: { reason: "on_battery" },
};

export function sampleMemoryStatus(
  overrides: Partial<MemoryStatus> = {},
): MemoryStatus {
  return {
    files: 3100,
    symbols: 18420,
    records: 128,
    vectors_embedded: 12800,
    vectors_total: 12800,
    embedder: { state: "ready" },
    last_indexed_at: SAMPLE_INDEXED_AT,
    ...overrides,
  };
}

export function sampleSwitch(
  overrides: Partial<SemanticSearchStatus> = {},
): SemanticSearchStatus {
  return {
    enabled: true,
    embedder: { state: "ready" },
    model: SAMPLE_MODEL,
    ...overrides,
  };
}

export { SAMPLE_PROJECT_ID };
