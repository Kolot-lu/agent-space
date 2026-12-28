import { Overlay, Scroll, Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import { Button, Icon, SegmentedControl, TextInput } from "../../../ui";
import type { RemoteBrowser } from "./remote-browser";

/**
 * Choose a folder on a remote device: browse its directories or clone a repo there.
 * Paths are plain text with the device name; nothing opens through laptop file APIs.
 */
export function RemoteChooser(props: {
  readonly device: string;
  readonly browser: RemoteBrowser;
}) {
  const b = props.browser;
  return (
    <View testID="projects-create-remote" class="gap-2.5">
      <SegmentedControl
        testID="projects-create-remote-mode"
        accessibilityLabel="How to choose the folder"
        value={b.mode()}
        onChange={(value) => b.mode.set(value)}
        options={[
          { value: "browse", label: "Browse folders" },
          { value: "clone", label: "Clone a repo" },
        ]}
      />
      <Text testID="projects-create-remote-path" class="font-mono text-[12px] text-muted-foreground">
        {`${props.device}: ${b.listing()?.path ?? "…"}`}
      </Text>
      <If when={b.mode() === "browse"}>
        <Scroll class="max-h-[220px] rounded-(--radius-panel) border border-border" contentClass="p-1 gap-0.5">
          <If when={b.listing()?.parent != null}>
            <DirRow
              testID="projects-create-remote-up"
              label=".."
              onPress={() => void b.open(b.listing()!.parent)}
            />
          </If>
          <Each of={b.listing()?.entries ?? []} key={(e) => e.path}>
            {(entry) => (
              <DirRow
                testID={`projects-create-remote-dir-${entry().name}`}
                label={entry().name}
                git={entry().is_git}
                onPress={() => void b.open(entry().path)}
              />
            )}
          </Each>
        </Scroll>
        <View class="flex-row gap-2">
          <Button
            label="Use this folder"
            variant="primary"
            testID="projects-create-remote-use"
            disabled={b.listing() == null || b.loading()}
            busy={b.loading()}
            onPress={() => void b.useCurrent()}
          />
          <Button
            label="New folder"
            testID="projects-create-remote-new"
            disabled={b.listing() == null || b.loading() || b.naming()}
            onPress={b.startFolder}
          />
        </View>
        <If when={b.naming()}>
          <NewFolder browser={b} />
        </If>
      </If>
      <If when={b.mode() === "clone"}>
        <TextInput
          testID="projects-create-remote-url"
          accessibilityLabel="Repository URL"
          placeholder="https://… or git@…"
          value={b.cloneUrl()}
          onChange={b.cloneUrl.set}
        />
        <TextInput
          testID="projects-create-remote-name"
          accessibilityLabel="Folder name"
          placeholder="Folder name (optional)"
          value={b.cloneName()}
          onChange={b.cloneName.set}
        />
        <Text class="text-[12px] text-muted-foreground">
          {`Cloned on ${props.device} into the folder above, with that device's own git credentials.`}
        </Text>
        <Button
          label="Clone and continue"
          variant="primary"
          class="self-start"
          testID="projects-create-remote-clone"
          disabled={b.loading()}
          busy={b.loading()}
          onPress={() => void b.clone()}
        />
      </If>
      <If when={b.error() != null}>
        <Text testID="projects-create-remote-error" class="text-[13px] text-destructive">
          {b.error()}
        </Text>
      </If>
    </View>
  );
}

function NewFolder(props: { readonly browser: RemoteBrowser }) {
  const b = props.browser;
  return (
    <View testID="projects-create-remote-new-folder" class="flex-row items-center gap-2">
      {/* Draws nothing: it takes Escape first, so that closes this field and not the dialog. */}
      <Overlay onCancel={b.cancelFolder} />
      <TextInput
        testID="projects-create-remote-new-name"
        accessibilityLabel="New folder name"
        placeholder="New folder name"
        class="flex-1"
        autoFocus
        value={b.folderName()}
        onChange={b.folderName.set}
        onSubmit={() => void b.createFolder()}
      />
      <Button
        label="Create"
        testID="projects-create-remote-new-create"
        disabled={b.loading()}
        onPress={() => void b.createFolder()}
      />
      <Button
        label="Cancel"
        variant="ghost"
        testID="projects-create-remote-new-cancel"
        onPress={b.cancelFolder}
      />
    </View>
  );
}

function DirRow(props: {
  readonly testID: string;
  readonly label: string;
  readonly git?: boolean;
  readonly onPress: () => void;
}) {
  return (
    <NshButton
      testID={props.testID}
      onPress={props.onPress}
      class="flex-row items-center gap-2 px-2 py-1 rounded-(--radius-sm) hover:bg-surface-2 active:bg-surface-3"
    >
      <Icon name="folder" size={12} color="fg-2" decorative />
      <Text class="flex-1 text-[13px] text-foreground truncate">{props.label}</Text>
      <If when={props.git === true}>
        <Text class="text-[11px] text-fg-3">git</Text>
      </If>
    </NshButton>
  );
}
