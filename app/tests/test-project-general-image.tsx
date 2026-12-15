import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { createDaemonClient } from "../src/api";
import { PROTOCOL_VERSION } from "../src/api/constants";
import { FakeWebSocket } from "../src/api/fake-socket";
import type { ClientMessage, Project, ServerMessage } from "../src/generated";
import {
  SAMPLE_ICON_PNG_DATA_URL,
  SAMPLE_IMAGE_DATA_BY_ID,
} from "../src/features/projects/sample-projects";
import { ProjectGeneralSettings } from "../src/features/settings";

/** Landing fixture project id from `SAMPLE_IMAGE_DATA_BY_ID`. */
const PROJECT_ID = "22222222-2222-4222-8222-222222222222";

const PROJECT: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1_700_000_000_000,
  root: "/tmp/shop-api",
  description: "Orders and payments",
  icon: { kind: "image", url: "kas-data://projects/x/icon.png" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

function Harness() {
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const client = createDaemonClient({
    token: "test-token",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    let message: ClientMessage;
    try {
      message = JSON.parse(data) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      queueMicrotask(() => ready.set(true));
    }
  };
  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }
  client.start();
  const imageData =
    SAMPLE_IMAGE_DATA_BY_ID[PROJECT_ID] ?? SAMPLE_ICON_PNG_DATA_URL;
  return (
    <View class="flex-1 bg-background">
      <If when={ready()}>
        <ProjectGeneralSettings
          client={client}
          project={PROJECT}
          imageData={imageData}
          pickImage={async () => null}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
