import type {
  BackgroundGate,
  EmbedderState,
  PauseReason,
} from "../../generated";

export type SemanticCardKind =
  | "off"
  | "downloading"
  | "indexing"
  | "paused"
  | "ready"
  | "failed";

export type SemanticStateInput = {
  readonly enabled: boolean;
  readonly embedder: EmbedderState;
  readonly vectorsEmbedded: number;
  readonly vectorsTotal: number;
  readonly gate: BackgroundGate | null;
};

/**
 * Maps switch, embedder, coverage and the background gate to a card state.
 */
export function semanticCardKind(input: SemanticStateInput): SemanticCardKind {
  if (!input.enabled || input.embedder.state === "disabled") {
    return "off";
  }
  if (input.embedder.state === "failed") {
    return "failed";
  }
  if (
    input.embedder.state === "downloading" ||
    input.embedder.state === "not_downloaded"
  ) {
    return "downloading";
  }
  if (isIndexing(input.vectorsEmbedded, input.vectorsTotal)) {
    return input.gate?.state === "paused" ? "paused" : "indexing";
  }
  return "ready";
}

/** Search-mode copy for the index stats line. */
export function searchModeLabel(kind: SemanticCardKind): string {
  if (kind === "ready") {
    return "Meaning + keyword";
  }
  if (kind === "indexing" || kind === "paused") {
    return "Keyword (meaning partly ready)";
  }
  return "Keyword only";
}

/** Human reason for a paused background gate. */
export function pauseReasonCopy(reason: PauseReason): string {
  switch (reason.reason) {
    case "on_battery":
      return "Background work follows the device profile. It resumes when you plug in.";
    case "cpu_busy":
      return "Background work follows the device profile. It resumes when the CPU is free.";
    case "memory_low":
      return "Background work follows the device profile. It resumes when more memory is free.";
    case "heavy_running":
      return "Background work follows the device profile. It resumes when heavy commands finish.";
  }
}

/** Short pause chip: `Paused · on battery`. */
export function pauseChipLabel(reason: PauseReason): string {
  switch (reason.reason) {
    case "on_battery":
      return "Paused · on battery";
    case "cpu_busy":
      return "Paused · CPU busy";
    case "memory_low":
      return "Paused · memory low";
    case "heavy_running":
      return "Paused · heavy commands";
  }
}

function isIndexing(embedded: number, total: number): boolean {
  return total > 0 && embedded < total;
}
