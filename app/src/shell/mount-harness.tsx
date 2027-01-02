import { mount, type JSX } from "nsh";
import { Window } from "nsh/desktop";

/** Mounts a screenshot or test harness component in the main window. */
export function mountInMainWindow(Harness: () => JSX.Element, title?: string): void {
  mount(() => (
    <Window id="main" title={title}>
      <Harness />
    </Window>
  ));
}
