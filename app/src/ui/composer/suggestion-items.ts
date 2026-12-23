/** One row of the `@` / `/` popup. `label` is what a pick inserts after the trigger. */
export type SuggestionItem = {
  readonly id: string;
  readonly kind: "agent" | "file" | "command";
  readonly label: string;
  readonly detail?: string;
};

/** An agent offered by `@`. */
export type MentionAgent = {
  readonly id: string;
  readonly name: string;
  /** Short status text shown dimmed on the right. */
  readonly status?: string;
};

/** A skill offered by `/`. */
export type CommandEntry = {
  readonly name: string;
  readonly description?: string;
};

/** Where the composer gets its suggestions; every part is optional. */
export type SuggestionSources = {
  readonly agents?: () => readonly MentionAgent[];
  /** Repo-relative paths matching a query, best first. */
  readonly searchFiles?: (query: string) => Promise<readonly string[]>;
  readonly commands?: () => readonly CommandEntry[];
};

export function mentionAgentItems(
  agents: readonly MentionAgent[],
): SuggestionItem[] {
  return agents.map((agent) => ({
    id: `agent:${agent.id}`,
    kind: "agent",
    label: agent.name,
    detail: agent.status,
  }));
}

export function commandItems(
  commands: readonly CommandEntry[],
): SuggestionItem[] {
  return commands.map((command) => ({
    id: `command:${command.name}`,
    kind: "command",
    label: command.name,
    detail: command.description,
  }));
}

/** Items whose label contains `query` (case-insensitive), prefix matches first, capped. */
export function rankByQuery(
  items: readonly SuggestionItem[],
  query: string,
  limit: number,
): SuggestionItem[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") {
    return items.slice(0, limit);
  }
  const starts: SuggestionItem[] = [];
  const contains: SuggestionItem[] = [];
  for (const item of items) {
    const at = item.label.toLowerCase().indexOf(needle);
    if (at === 0) {
      starts.push(item);
    } else if (at > 0) {
      contains.push(item);
    }
  }
  return [...starts, ...contains].slice(0, limit);
}

/** Splits `label` around the first case-insensitive match of `query` for bold rendering. */
export function splitMatch(
  label: string,
  query: string,
): { readonly before: string; readonly match: string; readonly after: string } {
  const needle = query.trim().toLowerCase();
  const at = needle === "" ? -1 : label.toLowerCase().indexOf(needle);
  if (at < 0) {
    return { before: label, match: "", after: "" };
  }
  return {
    before: label.slice(0, at),
    match: label.slice(at, at + needle.length),
    after: label.slice(at + needle.length),
  };
}
