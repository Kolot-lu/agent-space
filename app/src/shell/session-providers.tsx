import { ProvidersScreen } from "../features/providers";
import type { AppSession } from "./app-session";

/**
 * Providers screen fed from the app session: the full-window welcome or the page in the shell.
 */
export function SessionProviders(props: {
  readonly session: AppSession;
}) {
  const session = props.session;
  return (
    <ProvidersScreen
      variant="welcome"
      store={session.providerSetup}
      gitSetup={session.gitSetup}
      catalog={session.providers() ?? undefined}
      doctorReport={session.report()}
      doctorError={session.doctorError()}
      daemonMissing={session.daemonMissing()}
      doctorLoading={session.doctorLoading()}
      onRecheckDoctor={session.recheckDoctor}
      onRetryDaemon={() => void session.connectDaemon()}
      onContinue={session.goToProjects}
      onManage={() => session.openSettings("providers")}
    />
  );
}
