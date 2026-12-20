import type { RuleInput, RuleScope, RuleView } from "../../generated";
import { parseTags } from "../memory/add-record-form";

export type RuleDraft = {
  readonly title: string;
  readonly body: string;
  readonly scopeKind: "project" | "role" | "module" | "glob";
  readonly role: string;
  readonly moduleId: string;
  readonly glob: string;
  readonly tags: string;
};

/** Empty draft for Add rule. */
export function emptyRuleDraft(): RuleDraft {
  return {
    title: "",
    body: "",
    scopeKind: "project",
    role: "",
    moduleId: "",
    glob: "",
    tags: "",
  };
}

/** Draft filled from an existing rule. */
export function draftFromRule(rule: RuleView): RuleDraft {
  const scope = rule.scope;
  return {
    title: rule.title,
    body: rule.body,
    scopeKind: scope.type,
    role: scope.type === "role" ? scope.value : "",
    moduleId: scope.type === "module" ? scope.value : "",
    glob: scope.type === "glob" ? scope.value : "",
    tags: rule.tags.join(", "),
  };
}

/** Scope from the picker fields. */
export function scopeFromDraft(draft: RuleDraft): RuleScope {
  if (draft.scopeKind === "role") {
    return { type: "role", value: draft.role.trim() };
  }
  if (draft.scopeKind === "module") {
    return { type: "module", value: draft.moduleId };
  }
  if (draft.scopeKind === "glob") {
    return { type: "glob", value: draft.glob.trim() };
  }
  return { type: "project" };
}

/** Wire input for add / edit / approve-with-edit. */
export function inputFromDraft(draft: RuleDraft): RuleInput {
  return {
    title: draft.title.trim(),
    body: draft.body.trim(),
    scope: scopeFromDraft(draft),
    tags: parseTags(draft.tags),
  };
}

/** True when CheckRule has enough text to run. */
export function draftReadyToCheck(draft: RuleDraft): boolean {
  return draft.title.trim() !== "";
}
