import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { AppStarting } from "../src/shell/app-starting";

/** Startup screen entry: the dot circles live. */
mount(() => (
  <Window id="main">
    <AppStarting />
  </Window>
));
