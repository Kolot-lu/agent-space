import type { IconColorToken, IconName } from "../../ui";
import type { SemanticCardKind } from "./semantic-state";

export type SemanticCardCopy = {
  readonly icon: IconName;
  readonly iconColor: IconColorToken;
  readonly title: string;
  readonly text: string;
};

/**
 * Title, body and icon for each semantic-search card state.
 */
export function semanticCardCopy(input: {
  readonly kind: SemanticCardKind;
  readonly projectName: string;
  readonly chunks: number;
  readonly lastIndexed: string | null;
  readonly failReason: string | null;
  readonly modelBytes: number | null;
  readonly formatSize: (bytes: number) => string;
  readonly formatCount: (value: number) => string;
}): SemanticCardCopy {
  switch (input.kind) {
    case "unavailable":
      return {
        icon: "search",
        iconColor: "fg-2",
        title: "Semantic search is not available",
        text: UNAVAILABLE_HELP,
      };
    case "off":
      return {
        icon: "search",
        iconColor: "fg-2",
        title: "Semantic search is off",
        text: `Agents use keyword search. Turn on to let them search by meaning. Downloads a local model${sizeHint(input.modelBytes, input.formatSize)} once; nothing leaves this computer.`,
      };
    case "downloading":
      return {
        icon: "arrow-right",
        iconColor: "accent",
        title: "Downloading the search model",
        text: "One time, for all projects. Cancel turns semantic search off; agents keep using keyword search.",
      };
    case "indexing":
      return {
        icon: "refresh",
        iconColor: "s-run",
        title: `Model ready · indexing ${input.projectName}`,
        text: "Agents can already search the parts that are done.",
      };
    case "waiting":
      return {
        icon: "clock",
        iconColor: "s-wait",
        title: "Model ready · waiting for its turn",
        text: "Agents can already search the parts that are done.",
      };
    case "paused":
      return {
        icon: "pause",
        iconColor: "s-wait",
        title: "Model ready · indexing paused",
        text: "Background work follows the device profile.",
      };
    case "ready": {
      const when =
        input.lastIndexed != null
          ? `Last indexed ${input.lastIndexed}. `
          : "";
      return {
        icon: "check-circle",
        iconColor: "s-done",
        title: `Semantic search is on · ${input.formatCount(input.chunks)} chunks`,
        text: `${when}Agents search by meaning and by keyword.`,
      };
    }
    case "failed":
      return {
        icon: "x-circle",
        iconColor: "s-fail",
        title: `Download failed: ${input.failReason ?? "unknown error"}`,
        text: "Semantic search stays off; agents use keyword search. Retry starts the download again.",
      };
  }
}

export const UNAVAILABLE_HELP =
  "Semantic search is not available on this computer; keyword search still works.";

/** Data-row helper under the semantic-search title. */
export function dataRowHelp(
  modelBytes: number | null,
  formatSize: (bytes: number) => string,
): string {
  return `For all projects on this computer. A local model${sizeHint(modelBytes, formatSize)} lets agents search by meaning; without it they use keyword search.`;
}

function sizeHint(
  bytes: number | null,
  formatSize: (bytes: number) => string,
): string {
  if (bytes == null || bytes <= 0) {
    return "";
  }
  return ` (${formatSize(bytes)})`;
}

/** Data-row label after “Semantic search:”. */
export function dataRowLabel(
  kind: SemanticCardKind,
  downloadPercent: number,
): { readonly label: string; readonly tone: "done" | "off" | "busy" } {
  if (kind === "unavailable") {
    return { label: "Not available", tone: "off" };
  }
  if (kind === "off" || kind === "failed") {
    return { label: "Off", tone: "off" };
  }
  if (kind === "downloading") {
    return { label: `Downloading ${downloadPercent} %`, tone: "busy" };
  }
  return { label: "On · model ready", tone: "done" };
}
