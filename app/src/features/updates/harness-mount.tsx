import { mount, type JSX } from "nsh";
import { Window } from "nsh/desktop";

/** Mounts a harness component in the app window. */
export function mountInWindow(Harness: () => JSX.Element): void {
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
