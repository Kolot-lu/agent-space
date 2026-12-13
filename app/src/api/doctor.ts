import type { DoctorReport } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Runs Doctor and returns the report (`doctor`).
 */
export async function getDoctorReport(client: DaemonClient): Promise<DoctorReport> {
  const outcome = await client.request({ type: "doctor" });
  return expectOutput(outcome, "doctor", "doctor").report;
}
