import { Text, View } from "nsh";
import type { ProjectPreview, RepoPreview } from "../../../generated";
import { Button, Checkbox, Icon, displayHomePath } from "../../../ui";
import type { ImportController } from "./import-controller";

export type RepoCellProps = {
  readonly controller: ImportController;
  readonly project: ProjectPreview;
  readonly repo: RepoPreview;
};

/** One archived repo: found here, missing with ways to fix it, or the user's choice. */
export function RepoCell(props: RepoCellProps) {
  const { controller: c, project, repo } = props;
  const draft = () => c.repoDraft(project.id, repo.name);
  const testID = (part: string): string => `import-repo-${part}-${project.id}-${repo.name}`;
  return (
    <View testID={`import-repo-${project.id}-${repo.name}`} class="gap-1.5">
      <If when={draft() == null && !repo.missing}>
        <View class="flex-row items-center gap-1.5">
          <Icon name="check-circle" size={12} color="s-done" decorative />
          <Text class="flex-1 text-[12px] text-foreground">
            Found <Text class="font-mono text-fg-3">{displayHomePath(repo.original_path)}</Text>
          </Text>
        </View>
      </If>
      <If when={draft() == null && repo.missing}>
        <View class="gap-1.5">
          <View class="flex-row items-center gap-1.5">
            <Icon name="warn" size={12} color="s-wait" decorative />
            <Text class="flex-1 text-[12px] text-s-wait">
              {`Missing · was ${displayHomePath(repo.original_path)}`}
            </Text>
          </View>
          <View class="flex-row flex-wrap gap-1.5">
            <Button
              label="Choose folder…"
              icon="folder"
              size="sm"
              testID={testID("folder")}
              onPress={() => {
                void c.chooseRepoFolder(project.id, repo.name);
              }}
            />
            <If when={repo.remote != null}>
              <Button
                label="Clone from remote"
                icon="branch"
                size="sm"
                testID={testID("clone")}
                onPress={() => {
                  void c.chooseCloneTarget(project.id, repo.name, repo.remote ?? "");
                }}
              />
            </If>
          </View>
        </View>
      </If>
      <If when={draft() != null}>
        <View class="gap-1">
          <Text testID={testID("chosen")} class="text-[12px] text-foreground">
            {() => {
              const chosen = draft();
              if (chosen == null) {
                return "";
              }
              return chosen.kind === "folder"
                ? `Using ${displayHomePath(chosen.path)}`
                : `Clone into ${displayHomePath(chosen.into)}`;
            }}
          </Text>
          <If when={draft()?.kind === "folder"}>
            <Checkbox
              checked={(() => {
                const chosen = draft();
                return chosen?.kind === "folder" && chosen.confirmMismatch;
              })()}
              testID={testID("mismatch")}
              onChange={() => c.toggleMismatch(project.id, repo.name)}
            >
              <Text class="text-[12px] text-fg-3">Use it even if its remote differs</Text>
            </Checkbox>
          </If>
          <Button
            label="Leave it missing"
            variant="link"
            size="sm"
            testID={testID("clear")}
            onPress={() => c.setRepo(project.id, repo.name, null)}
          />
        </View>
      </If>
    </View>
  );
}
