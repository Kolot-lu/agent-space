import type { AgentId } from "../../generated";

/** Current pane in the workspace sidebar / main area. */
export type WorkspaceSelection =
  | { readonly type: "feed" }
  | { readonly type: "agents" }
  | { readonly type: "tasks" }
  | { readonly type: "plan" }
  | { readonly type: "messages" }
  | { readonly type: "changes" }
  | { readonly type: "memory" }
  | { readonly type: "rules" }
  | { readonly type: "settings" }
  | { readonly type: "agent"; readonly id: AgentId };
