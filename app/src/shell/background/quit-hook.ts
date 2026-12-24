import { Application } from "nsh/desktop";

/** The app-quit calls the background session needs; the real `Application` by default. */
export type QuitApp = {
  /** Listens to the user's quit request (quit key or menu); returns the unsubscribe. */
  readonly onQuitRequest: (listener: () => void) => () => void;
  /** Quits the app (also answers a pending quit request). */
  readonly quit: () => void;
  /** Cancels a pending quit request. */
  readonly cancelQuitRequest: () => void;
};

/**
 * `Application` from nsh as a {@link QuitApp}. `afterQuit` runs after `quit()`: closing the
 * main window there still ends the app on Windows and Linux where the host does not let it
 * quit the application.
 */
export function nshQuitApp(afterQuit?: () => void): QuitApp {
  return {
    onQuitRequest: (listener) => Application.on("quitRequest", listener),
    quit: () => {
      Application.quit();
      afterQuit?.();
    },
    cancelQuitRequest: () => Application.cancelQuitRequest(),
  };
}

/**
 * Sends every quit request to `onRequest`, which decides and then quits or cancels.
 * Where the host cannot listen (an embedded view), quitting simply stays the platform's.
 */
export function interceptQuit(app: QuitApp, onRequest: () => void): () => void {
  try {
    return app.onQuitRequest(onRequest);
  } catch {
    return () => {};
  }
}

/**
 * Whether the main window's close button quits through the same flow: on Windows and
 * Linux closing the last window ends the app, so the close is intercepted to ask first.
 * macOS keeps its usual close (the app stays in the Dock; Command-Q asks).
 */
export function closeQuitsApp(platform: string): boolean {
  return platform !== "darwin";
}
