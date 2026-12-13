import type { CommandOutput, Outcome } from "../generated";
import { DaemonError } from "./errors";

type OutputOfType<T extends CommandOutput["type"]> = Extract<
  CommandOutput,
  { type: T }
>;

/**
 * Narrows a successful {@link Outcome} to the expected {@link CommandOutput} variant.
 * Throws {@link DaemonError} on failure or unexpected output type.
 */
export function expectOutput<T extends CommandOutput["type"]>(
  outcome: Outcome,
  type: T,
  command: string,
): OutputOfType<T> {
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== type) {
    throw new DaemonError(
      "internal",
      `unexpected ${command} outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output as OutputOfType<T>;
}
