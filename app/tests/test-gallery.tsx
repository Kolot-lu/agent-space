import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { GalleryScreen } from "../src/features/gallery/gallery-screen";

/** Headless gallery entry: no daemon (Anton: skip load waits). */
mount(() => (
  <Window id="main">
    <GalleryScreen />
  </Window>
));
