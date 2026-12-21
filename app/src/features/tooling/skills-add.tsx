import { Text, View } from "nsh";
import { Banner, Button, Checkbox, TextInput } from "../../ui";
import type { SkillsController } from "./skills-controller";

export type SkillsAddProps = {
  readonly controller: SkillsController;
};

/** From folder and From git forms. */
export function SkillsAdd(props: SkillsAddProps) {
  const controller = props.controller;
  return (
    <View class="gap-2">
      <If when={controller.addKind() === "folder"}>
        <View testID="skills-add-folder" class="gap-2">
          <SkillNameField controller={controller} />
          <FieldLabel text="Folder" />
          <Text class="font-mono text-[12px] text-muted-foreground">
            {controller.folderPath()}
          </Text>
          <Checkbox
            checked={controller.global()}
            testID="skills-global"
            accessibilityLabel="Available in all projects"
            onChange={controller.setGlobal}
          >
            <Text class="text-[13px] leading-[18px] text-foreground">
              Available in all projects
            </Text>
          </Checkbox>
          <AddActions controller={controller} />
        </View>
      </If>
      <If when={controller.addKind() === "git"}>
        <View testID="skills-add-git" class="gap-2">
          <FieldLabel text="Git URL" />
          <TextInput
            value={controller.gitUrl()}
            placeholder="https://git.example/team/skills"
            accessibilityLabel="Git URL"
            testID="skills-git-url"
            onChange={controller.setGitUrl}
          />
          <FieldLabel text="Ref" />
          <TextInput
            value={controller.gitRev()}
            placeholder="Optional branch or tag"
            accessibilityLabel="Git ref"
            testID="skills-git-rev"
            onChange={controller.setGitRev}
          />
          <SkillNameField controller={controller} />
          <AddActions controller={controller} />
        </View>
      </If>
      <If when={controller.addError()}>
        {(message) => (
          <Banner tone="fail" testID="skills-add-error">
            <Text class="text-[13px] leading-[18px] text-foreground">
              {message()}
            </Text>
          </Banner>
        )}
      </If>
    </View>
  );
}

function SkillNameField(props: { readonly controller: SkillsController }) {
  return (
    <View class="gap-1">
      <FieldLabel text="Name" />
      <TextInput
        value={props.controller.skillName()}
        placeholder="Must match the SKILL.md name"
        accessibilityLabel="Skill name"
        testID="skills-name"
        onChange={props.controller.setSkillName}
      />
    </View>
  );
}

function FieldLabel(props: { readonly text: string }) {
  return (
    <Text class="text-[12px] leading-[16px] text-muted-foreground">
      {props.text}
    </Text>
  );
}

function AddActions(props: { readonly controller: SkillsController }) {
  return (
    <View class="flex-row items-center gap-2">
      <Button
        label="Add skill"
        variant="primary"
        testID="skills-add-submit"
        onPress={() => {
          void props.controller.submitAdd();
        }}
      />
      <Button
        label="Cancel"
        testID="skills-add-cancel"
        onPress={props.controller.closeAdd}
      />
    </View>
  );
}
