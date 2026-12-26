import { ProvidersScreen } from "../features/providers";
import type { AppSession } from "./app-session";

/**
 * Providers screen fed from the app session: the full-window welcome or the page in the shell.
 */
export function SessionProviders(props: {
  readonly session: AppSession;
  readonly variant: "welcome" | "page";
}) {
  const session = props.session;
  const isPage = props.variant === "page";
  return (
    <ProvidersScreen
      variant={props.variant}
      store={session.providerSetup}
      gitSetup={session.gitSetup}
      catalog={session.providers() ?? undefined}
      doctorReport={session.report()}
      doctorError={session.doctorError()}
      daemonMissing={session.daemonMissing()}
      doctorLoading={session.doctorLoading()}
      onRecheckDoctor={session.recheckDoctor}
      onRetryDaemon={() => void session.connectDaemon()}
      onContinue={isPage ? undefined : session.goToProjects}
      onManage={() => session.openSettings("providers")}
      onFailover={isPage ? () => session.openSettings("providers") : undefined}
    />
  );
}
