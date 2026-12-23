import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { SentAttachmentsHarness } from "./sent-attachments-harness";

mount(() => (
  <Window id="sent-attachments-remote-shot">
    <SentAttachmentsHarness device={"dev-vps"} />
  </Window>
));
