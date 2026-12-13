import type { ModelChoice, NewAgent, PermissionMode } from "../../generated";
import { copyChoice } from "../settings";

/**
 * Daemon `RoleName` slug: `^[a-z][a-z0-9-]{0,31}$` (`kas-domain` `validate_slug`).
 */
export const ROLE_NAME_PATTERN = /^[a-z][a-z0-9-]{0,31}$/;

/** Wait after role edits before calling `resolve_model`. */
export const ROLE_RESOLVE_DEBOUNCE_MS = 280;

export type NewAgentDraft = {
  readonly name: string;
  readonly role: string;
  readonly model: ModelChoice;
  readonly permissionMode: PermissionMode;
};

export type NewAgentFieldErrors = {
  readonly name?: string;
  readonly role?: string;
};

/**
 * Field errors for the new-agent form. Name: required and unique (case-insensitive).
 * Role: required and a daemon role slug.
 */
export function validateNewAgent(
  fields: { readonly name: string; readonly role: string },
  existingNames: readonly string[],
): NewAgentFieldErrors {
  const name = fields.name.trim();
  const role = fields.role.trim();
  let nameError: string | undefined;
  let roleError: string | undefined;
  if (name.length === 0) {
    nameError = "Name is required.";
  } else if (
    existingNames.some((existing) => existing.toLowerCase() === name.toLowerCase())
  ) {
    nameError = "An agent with this name already exists.";
  }
  if (role.length === 0) {
    roleError = "Role is required.";
  } else if (!ROLE_NAME_PATTERN.test(role)) {
    roleError = "Role must be a lowercase slug (letter, then letters, digits or hyphens, max 32).";
  }
  return { name: nameError, role: roleError };
}

/** True when either field has an error. */
export function hasNewAgentFieldErrors(errors: NewAgentFieldErrors): boolean {
  return errors.name != null || errors.role != null;
}

/** Builds the spawn payload. Always a worker. */
export function toNewAgent(form: NewAgentDraft): NewAgent {
  return {
    name: form.name.trim(),
    role: form.role.trim(),
    kind: "worker",
    model: copyChoice(form.model),
    permission_mode: form.permissionMode,
  };
}
