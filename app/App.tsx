import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { AppShell } from "./src/shell/app-shell";
import { createAppSession } from "./src/shell/app-session";

/**
 * Shell: daemon client + provider first-run → Projects; gallery stays a dev escape hatch.
 */
function App() {
  const session = createAppSession();
  session.connectDaemon();
  return <AppShell session={session} />;
}

mount(() => (
  <Window id="main">
    <App />
  </Window>
));
