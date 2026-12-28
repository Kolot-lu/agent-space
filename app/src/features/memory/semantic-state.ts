import type {
  BackgroundGate,
  EmbedderState,
  PauseReason,
  ProjectId,
} from "../../generated";

export type SemanticCardKind =
  | "unavailable"
  | "off"
  | "downloading"
  | "indexing"
  | "waiting"
  | "paused"
  | "ready"
  | "failed";

export type SemanticStateInput = {
  readonly enabled: boolean;
  readonly embedder: EmbedderState;
  readonly vectorsEmbedded: number;
  readonly vectorsTotal: number;
  readonly gate: BackgroundGate | null;
  /** Another project has the model's turn. */
  readonly waiting?: boolean;
};

/** Longer than a round of other projects' turns usually takes, so the card does not flicker. */
export const WAITING_AFTER_MS = 10_000;

/** When the shown project last made progress, and whether others have embedded since. */
export type EmbedTurn = {
  readonly project: ProjectId;
  readonly ownAt: number;
  readonly waiting: boolean;
};

/**
 * Folds one progress event of any project into the shown project's turn. Projects embed one
 * after another, so events of others for {@link WAITING_AFTER_MS} mean this one waits.
 */
export function nextEmbedTurn(
  previous: EmbedTurn | null,
  shown: ProjectId,
  event: ProjectId,
  nowMs: number,
): EmbedTurn {
  if (event === shown || previous?.project !== shown) {
    return { project: shown, ownAt: nowMs, waiting: false };
  }
  return { ...previous, waiting: nowMs - previous.ownAt >= WAITING_AFTER_MS };
}

/**
 * Maps switch, embedder, coverage and the background gate to a card state.
 */
export function semanticCardKind(input: SemanticStateInput): SemanticCardKind {
  if (input.embedder.state === "unavailable") {
    return "unavailable";
  }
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
    if (input.gate?.state === "paused") {
      return "paused";
    }
    return input.waiting === true ? "waiting" : "indexing";
  }
  return "ready";
}

/** Search-mode copy for the index stats line. */
export function searchModeLabel(kind: SemanticCardKind): string {
  if (kind === "ready") {
    return "Meaning + keyword";
  }
  if (kind === "indexing" || kind === "waiting" || kind === "paused") {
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
