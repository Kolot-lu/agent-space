import { mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import process from "process";
import { AppShell } from "./src/shell/app-shell";
import { createAppSession, type AppSession } from "./src/shell/app-session";
import { closeQuitsApp, interceptQuit, nshQuitApp } from "./src/shell/background";

/**
 * Shell: daemon client + provider first-run → Projects; gallery stays a dev escape hatch.
 */
function App(props: { readonly session: AppSession }) {
  return <AppShell session={props.session} />;
}

mount(() => {
  const open = signal(true);
  const closeQuits = closeQuitsApp(process.platform);
  const session = createAppSession(
    nshQuitApp(closeQuits ? () => open.set(false) : undefined),
  );
  session.connectDaemon();
  const requestQuit = () => void session.background.requestQuit();
  // Quitting asks first: an app-started daemon stops with the app unless agents keep working.
  interceptQuit(nshQuitApp(), requestQuit);
  return (
    <Window
      id="main"
      open={open()}
      onOpenChange={({ open: next }) => open.set(next)}
      closeOnPress={!closeQuits}
      onClosePress={closeQuits ? requestQuit : undefined}
    >
      <App session={session} />
    </Window>
  );
});
