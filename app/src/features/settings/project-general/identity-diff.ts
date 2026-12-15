import type { IconColor, Project } from "../../../generated";
import type { IconEditorMode } from "./identity-icon-editor";

/** Which identity fields the coordinator changed in this session. */
export type IdentityFieldMarks = {
  readonly icon: boolean;
  readonly name: boolean;
  readonly description: boolean;
  readonly atMs: number;
};

/** Segmented-control mode for the current project icon. */
export function modeFromIcon(project: Project): IconEditorMode {
  if (project.icon.kind === "image") {
    return "upload";
  }
  if (project.icon.kind === "emoji") {
    return "emoji";
  }
  return "monogram";
}

/** Emoji draft from the project, or empty for non-emoji icons. */
export function emojiFromProject(project: Project): string {
  return project.icon.kind === "emoji" ? project.icon.emoji : "";
}

/** Color draft from the project, or green when not emoji. */
export function colorFromProject(project: Project): IconColor {
  return project.icon.kind === "emoji" ? project.icon.color : "green";
}

/** First grapheme of a trimmed string, or empty. */
export function firstGrapheme(value: string): string {
  const trimmed = value.trim();
  if (trimmed === "") {
    return "";
  }
  if (typeof Intl !== "undefined" && "Segmenter" in Intl) {
    const segmenter = new Intl.Segmenter(undefined, {
      granularity: "grapheme",
    });
    const first = segmenter.segment(trimmed)[Symbol.iterator]().next()
      .value as { segment: string } | undefined;
    return first?.segment ?? "";
  }
  return Array.from(trimmed)[0] ?? "";
}

/**
 * Marks fields that differ between `before` and `after`.
 */
export function identityFieldMarks(
  before: Project,
  after: Project,
  atMs: number,
): IdentityFieldMarks {
  return {
    icon: JSON.stringify(before.icon) !== JSON.stringify(after.icon),
    name: before.name !== after.name,
    description: (before.description ?? "") !== (after.description ?? ""),
    atMs,
  };
}

/**
 * Formats a local clock time as `HH:MM` for the coordinator marker.
 */
export function formatCoordinatorTime(atMs: number): string {
  const date = new Date(atMs);
  const hours = String(date.getHours()).padStart(2, "0");
  const minutes = String(date.getMinutes()).padStart(2, "0");
  return `${hours}:${minutes}`;
}

/** True when two project icons are the same kind and payload. */
export function iconEqual(
  left: Project["icon"],
  right: Project["icon"],
): boolean {
  if (left.kind !== right.kind) {
    return false;
  }
  if (left.kind === "emoji" && right.kind === "emoji") {
    return left.emoji === right.emoji && left.color === right.color;
  }
  if (left.kind === "image" && right.kind === "image") {
    return left.url === right.url;
  }
  return true;
}
