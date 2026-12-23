import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { DaemonMissing } from "../src/features/doctor";
import { installCommand } from "../src/api/daemon-binary";

mount(() => (
  <Window id="main">
    <DaemonMissing command={installCommand("windows")} platform="windows" />
  </Window>
));
