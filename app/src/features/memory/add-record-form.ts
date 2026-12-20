import type { MemoryKind } from "../../api";

export type AddRecordDraft = {
  readonly kind: MemoryKind;
  readonly title: string;
  readonly body: string;
  readonly tags: string;
};

export type AddRecordErrors = {
  readonly kind?: string;
  readonly title?: string;
  readonly body?: string;
  readonly tags?: string;
};

const TAG_PATTERN = /^[a-z0-9-]+$/;

/** Empty Add record draft, defaulting to Decision. */
export function emptyAddRecordDraft(): AddRecordDraft {
  return { kind: "decision", title: "", body: "", tags: "" };
}

/** Splits a comma list into trimmed tags. */
export function parseTags(raw: string): string[] {
  return raw
    .split(",")
    .map((tag) => tag.trim().toLowerCase())
    .filter((tag) => tag !== "");
}

/**
 * Client-side Add record checks. The daemon still validates on write.
 */
export function validateAddRecord(draft: AddRecordDraft): AddRecordErrors {
  const errors: {
    kind?: string;
    title?: string;
    body?: string;
    tags?: string;
  } = {};
  if (
    draft.kind !== "decision" &&
    draft.kind !== "fact" &&
    draft.kind !== "known_issue"
  ) {
    errors.kind = "Choose Decision, Fact or Known issue.";
  }
  const title = draft.title.trim();
  if (title === "") {
    errors.title = "Enter a title.";
  } else if (title.length > 120) {
    errors.title = "Title must be 120 characters or fewer.";
  }
  const body = draft.body.trim();
  if (body === "") {
    errors.body = "Enter a body.";
  } else if (body.length > 4000) {
    errors.body = "Body must be 4000 characters or fewer.";
  }
  const tags = parseTags(draft.tags);
  if (tags.length > 12) {
    errors.tags = "Use at most 12 tags.";
  } else if (tags.some((tag) => tag.length > 32 || !TAG_PATTERN.test(tag))) {
    errors.tags = "Tags use lowercase letters, digits and hyphens, up to 32 characters.";
  }
  return errors;
}

/** True when the draft has no field errors. */
export function hasAddRecordErrors(errors: AddRecordErrors): boolean {
  return (
    errors.kind != null ||
    errors.title != null ||
    errors.body != null ||
    errors.tags != null
  );
}
