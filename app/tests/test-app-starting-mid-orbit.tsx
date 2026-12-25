import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { AppStarting } from "../src/shell/app-starting";

/** Startup screen with the dot frozen mid-orbit. */
mount(() => (
  <Window id="main">
    <AppStarting phase={0.62} />
  </Window>
));
