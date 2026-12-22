import type { ClientMessage, ServerMessage } from "../src/generated";
import { filterNodeDetail, filterPlanOverview } from "./tasks-filters-sample";

type RequestMessage = Extract<ClientMessage, { type: "request" }>;

/**
 * Answers the plan reads the Tasks filters use. Returns true when handled.
 */
export function handleFilterPlanCommand(args: {
  readonly message: RequestMessage;
  readonly reply: (message: ServerMessage) => void;
}): boolean {
  const { command, id } = args.message;
  if (command.type === "get_plan_overview") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "plan_overview", overview: filterPlanOverview() },
      },
    });
    return true;
  }
  if (command.type === "get_plan_node") {
    const detail = filterNodeDetail(command.node_id);
    args.reply({
      type: "response",
      id,
      outcome:
        detail == null
          ? { status: "failure", error: { code: "not_found", message: "Plan node not found." } }
          : { status: "success", output: { type: "plan_node_detail", detail } },
    });
    return true;
  }
  return false;
}
