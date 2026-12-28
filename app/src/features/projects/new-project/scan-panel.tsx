import { Text, View } from "nsh";
import { Button, LoadingIndicator, Panel } from "../../../ui";
import type { FolderScan } from "../../../generated";
import {
  repoRowsOf,
  scanHelpOf,
  scanTitleOf,
  type ScanKind,
} from "./scan-kind";

/**
 * Path row + "What we found" panel for a scanned folder.
 */
export function ScanPanel(props: {
  readonly path: string;
  readonly scan: FolderScan | null;
  readonly scanKind: ScanKind | null;
  readonly loading: boolean;
  readonly error: string | null;
  readonly createFirstCommitChosen: boolean;
  readonly firstCommitBranch: string;
  readonly disabled: boolean;
  readonly onChangeFolder: () => void;
  readonly onCreateFirstCommit: () => void;
  readonly onUndoFirstCommit: () => void;
}) {
  return (
    <View class="gap-3">
      <View class="gap-1.5">
        <Text class="text-[12px] leading-[16px] font-medium text-muted-foreground">
          Folder
        </Text>
        <View class="flex-row gap-2 items-center">
          <View class="flex-1 min-w-0 rounded-(--radius) border border-input bg-muted/40 px-2.5 py-1.5">
            <Text
              testID="projects-create-path"
              class="text-[13px] leading-[18px] text-foreground font-mono"
              style={{ numberOfLines: 1 }}
            >
              {props.path}
            </Text>
          </View>
          <Button
            label="Change…"
            testID="projects-create-change"
            onPress={props.onChangeFolder}
            disabled={props.disabled}
          />
        </View>
      </View>

      <If when={props.loading}>
        <LoadingIndicator
          testID="projects-create-scan-loading"
          label="Inspecting folder…"
        />
      </If>

      <If when={props.error != null && props.error !== ""}>
        <Text testID="projects-create-scan-error" class="text-[13px] text-destructive">
          {props.error}
        </Text>
      </If>

      <If when={props.scan != null && props.scanKind != null}>
        {() => {
          // Read on every use: another folder's scan replaces this one in place.
          const scan = () => props.scan!;
          const kind = () => props.scanKind!;
          return (
            <Panel testID="projects-create-scan" class="gap-2 bg-muted/40 px-3 py-2.5">
              <View class="flex-row items-center gap-2">
                <Text
                  testID="projects-create-scan-title"
                  class="flex-1 text-[13px] leading-[18px] font-semibold text-foreground"
                >
                  {scanTitleOf(kind(), scan().repos.length)}
                </Text>
                <If when={kind() === "noCommits"}>
                  <Text class="text-[12px] leading-[16px] text-fg-3">no commits yet</Text>
                </If>
                <If when={kind() === "plain"}>
                  <Text class="text-[12px] leading-[16px] text-fg-3">no git</Text>
                </If>
              </View>

              <If when={kind() === "git" || kind() === "multi"}>
                <View testID="projects-create-repo-rows" class="gap-1 pl-1">
                  <Each of={repoRowsOf(scan())} key={(row) => `${row.name}:${row.isRepo}`}>
                    {(row) => (
                      <View class="flex-row items-center gap-2 min-w-0">
                        <Text
                          class="min-w-0 shrink text-[12px] leading-[16px] font-mono text-foreground"
                          style={{ numberOfLines: 1 }}
                        >
                          {row().name}
                        </Text>
                        <If when={row().isRepo}>
                          <Text class="shrink-0 text-[12px] leading-[16px] text-fg-3">
                            {row().branch != null && row().branch !== ""
                              ? row().branch
                              : "branch unknown"}
                          </Text>
                        </If>
                        <If when={!row().isRepo}>
                          <Text class="shrink-0 text-[12px] leading-[16px] text-fg-3">
                            not a repository
                          </Text>
                        </If>
                      </View>
                    )}
                  </Each>
                </View>
              </If>

              <If when={kind() === "noCommits" && !props.createFirstCommitChosen}>
                <View class="flex-row items-start gap-2 flex-wrap">
                  <Text
                    testID="projects-create-nocommits-help"
                    class="flex-1 min-w-[200px] text-[13px] leading-[18px] text-foreground"
                  >
                    {scanHelpOf("noCommits", scan().repos.length)}
                  </Text>
                  <Button
                    label="Create first commit"
                    variant="primary"
                    size="sm"
                    testID="projects-create-first-commit"
                    onPress={props.onCreateFirstCommit}
                    disabled={props.disabled}
                  />
                </View>
              </If>

              <If when={kind() === "noCommits" && props.createFirstCommitChosen}>
                <View class="flex-row items-center gap-2 flex-wrap">
                  <Text
                    testID="projects-create-first-commit-pending"
                    class="flex-1 text-[13px] leading-[18px] text-foreground"
                  >
                    {`First commit will be created on ${props.firstCommitBranch}`}
                  </Text>
                  <Button
                    label="Undo"
                    variant="ghost"
                    size="sm"
                    testID="projects-create-first-commit-undo"
                    onPress={props.onUndoFirstCommit}
                    disabled={props.disabled}
                  />
                </View>
              </If>

              <If when={kind() !== "noCommits"}>
                <Text
                  testID="projects-create-scan-help"
                  class="text-[13px] leading-[18px] text-muted-foreground"
                >
                  {scanHelpOf(kind(), scan().repos.length)}
                </Text>
              </If>
            </Panel>
          );
        }}
      </If>
    </View>
  );
}
