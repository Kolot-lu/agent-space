import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { Button, EmptyState } from "../../ui";
import { ToolingRemoveDialog } from "./mcp-remove-dialog";
import { ToolingRequestBanner } from "./mcp-request-banner";
import { SkillsAdd } from "./skills-add";
import {
  createSkillsController,
  type PickSkillFolder,
  type SkillsController,
} from "./skills-controller";
import type { PendingSkillRequest } from "./skills-copy";
import { SkillsTable } from "./skills-table";
import { ToolingLoad } from "./tooling-load";

export type SkillsScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly pickFolder?: PickSkillFolder;
};

/** Project settings → Skills. */
export function SkillsScreen(props: SkillsScreenProps) {
  const controller = createSkillsController(
    props.client,
    props.project.id,
    props.pickFolder,
  );
  return (
    <View testID="skills-screen" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[860px] gap-4">
          <View class="flex-row items-start gap-3">
            <View class="flex-1 gap-1">
              <Text
                testID="skills-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Skills
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                Instruction packs given to agents of a role at start.
              </Text>
            </View>
            <AddButtons controller={controller} />
          </View>
          <ToolingLoad
            loading={controller.loading}
            error={controller.error}
            loadingLabel="Loading skills"
            errorTitle="Could not load skills"
          >
            <SkillsBody controller={controller} />
          </ToolingLoad>
        </View>
      </Scroll>
    </View>
  );
}

function AddButtons(props: { readonly controller: SkillsController }) {
  return (
    <View class="flex-row items-center gap-2">
      <Button
        label="From folder"
        icon="folder"
        testID="skills-from-folder"
        onPress={() => {
          void props.controller.openFolder();
        }}
      />
      <Button
        label="From git"
        icon="branch"
        testID="skills-from-git"
        onPress={props.controller.openGit}
      />
    </View>
  );
}

function SkillsBody(props: { readonly controller: SkillsController }) {
  const controller = props.controller;
  return (
    <View class="gap-4">
      <Each
        of={controller.requests()}
        key={(request: PendingSkillRequest) => request.changesetId}
      >
        {(request) => (
          <ToolingRequestBanner
            testID={`skills-request-${request().changesetId}`}
            icon="book"
            label={`coordinator requests ${request().name}`}
            text={`coordinator requests ${request().name} for roles ${request().roles} · ${request().reason}`}
            onApprove={() => {
              void controller.approve(request().changesetId);
            }}
            onReject={() => {
              void controller.reject(request().changesetId);
            }}
          />
        )}
      </Each>
      <SkillsAdd controller={controller} />
      <If
        when={controller.rows().length > 0}
        else={<SkillsEmpty />}
      >
        <SkillsTable controller={controller} />
      </If>
      <ToolingRemoveDialog
        open={controller.removeName() != null}
        name={controller.removeName() ?? ""}
        detail="Agents lose this skill on the next launch."
        testID="skills-remove-dialog"
        cancelTestID="skills-remove-cancel"
        confirmTestID="skills-remove-confirm"
        onCancel={() => controller.askRemove(null)}
        onConfirm={() => {
          void controller.confirmRemove();
        }}
      />
    </View>
  );
}

function SkillsEmpty() {
  return (
    <EmptyState
      testID="skills-empty"
      title="No skills yet"
      description="Add a folder or a git repository that contains a SKILL.md."
    />
  );
}
