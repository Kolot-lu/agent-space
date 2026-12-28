import { SAMPLE_AGENTS } from "../src/features/workspace";
import { mountTaskManage } from "./task-manage-harness";

mountTaskManage({
  status: { type: "cancelled" },
  cancellation: {
    at: Date.UTC(2026, 0, 15, 12, 30),
    by: { type: "agent", id: SAMPLE_AGENTS.find((agent) => agent.name === "backend")!.id },
    reason: "Replaced by the new orders service.",
  },
});
