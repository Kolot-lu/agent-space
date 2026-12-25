import type { PromptDelivery } from "../../generated";

/** How long the "sent to the running turn" / "queued" note stays under the composer. */
export const DELIVERY_NOTE_MS = 4000;

/**
 * The transient note shown after a send, or null when the message simply went out.
 * `target` is the agent's display name.
 */
export function deliveryNote(
  delivery: PromptDelivery | null | undefined,
  target: string,
): string | null {
  switch (delivery?.type) {
    case "steered":
      return `Sent to ${target}'s running turn`;
    case "queued_for_turn":
      return `Queued (#${delivery.position}) · sends when the turn ends`;
    case "queued":
      return `Waiting for a free session slot (#${delivery.position})`;
    default:
      return null;
  }
}
