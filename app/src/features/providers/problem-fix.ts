import type { SetupFix } from "../../generated";

/** What the primary button of a problem card does. */
export type ProblemStep = "sign_in" | "reinstall" | "install" | "use";

/** Title and primary action the daemon's fix kind calls for. The card never reads the message. */
export type ProblemPlan = {
  readonly title: string;
  readonly step: ProblemStep | null;
  readonly label: string;
};

/** Maps the daemon's fix kind to what the card says and offers. */
export function problemPlan(
  fix: SetupFix | undefined,
  name: string,
  found: readonly string[],
): ProblemPlan {
  switch (fix) {
    case "sign_in":
      return { title: "Sign-in expired", step: "sign_in", label: "Sign in again" };
    case "reinstall":
      return { title: "Program problem", step: "reinstall", label: "Reinstall" };
    case "install_copy":
      return { title: "Program problem", step: "install", label: "Install a KAS copy" };
    case "use_found":
      return {
        title: "Program problem",
        step: "use",
        label: found.length > 0 ? `Use ${found[0]}` : "Install a KAS copy",
      };
    case "install_failed":
      return { title: "Install failed", step: "install", label: "Try again" };
    default:
      return { title: `${name} needs attention`, step: null, label: "" };
  }
}
