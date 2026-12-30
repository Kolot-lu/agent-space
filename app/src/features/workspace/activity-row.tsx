import { View } from "nsh";
import { Badge } from "../../ui";
import type { AttachmentCache } from "../../api";
import type { AttachmentDto } from "../../generated";
import {
  ActivityErrorRow,
  ActivityExitedRow,
  ActivityLimitRow,
  ActivityPermissionRow,
  ActivityPlanRow,
  ActivitySessionRow,
  ActivityStartedRow,
  ActivityThoughtRow,
  ActivityUserRow,
} from "./activity-simple-rows";
import { ActivityToolRow } from "./activity-tool-row";
import { AssistantReply } from "./assistant-reply";
import type { TranscriptItem } from "./transcript";

export type ActivityRowProps = {
  readonly item: () => TranscriptItem;
  /** Whether a collapsible tool output is expanded (keyed outside the row). */
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
  /** Provider display name for limit timeline rows. */
  readonly providerName?: string;
  readonly attachmentCache?: AttachmentCache;
  readonly onOpenImage?: (item: AttachmentDto, src: string, at: number) => void;
  /** Whether a finished reply still waits for the user's answer (marked under the reply). */
  readonly isWaiting?: (reply: string) => boolean;
};

/**
 * One activity timeline row. Reads `item()` on every paint so List recycling
 * never shows another row's content, and streaming text / tool status update
 * in place. Text kinds are selectable with a shared Copy / Copy message menu.
 *
 * Kind bodies live in sibling modules; this file only dispatches.
 */
export function ActivityRow(props: ActivityRowProps) {
  return (
    <View
      testID={`activity-row-${props.item().id}`}
      class="py-0.5 gap-1 min-w-0"
    >
      <If when={props.item().type === "user"}>
        <ActivityUserRow
          item={props.item}
          attachmentCache={props.attachmentCache}
          onOpenImage={props.onOpenImage}
        />
      </If>
      <If when={props.item().type === "message"}>
        <AssistantReply
          testID={`activity-reply-${props.item().id}`}
          markdown={() => {
            const item = props.item();
            return item.type === "message" ? item.text : "";
          }}
          streaming={() => {
            const item = props.item();
            return item.type === "message" ? item.streaming : false;
          }}
        />
        <If
          when={(() => {
            const item = props.item();
            return (
              item.type === "message" &&
              !item.streaming &&
              props.isWaiting?.(item.text) === true
            );
          })()}
        >
          <Badge
            testID={`activity-waiting-${props.item().id}`}
            status="waiting"
            label="Waiting for your answer"
          />
        </If>
      </If>
      <If when={props.item().type === "thought"}>
        <ActivityThoughtRow item={props.item} />
      </If>
      <If when={props.item().type === "tool"}>
        <ActivityToolRow
          item={props.item}
          isOutputExpanded={props.isOutputExpanded}
          onToggleOutput={props.onToggleOutput}
        />
      </If>
      <If when={props.item().type === "started"}>
        <ActivityStartedRow item={props.item} />
      </If>
      <If when={props.item().type === "session"}>
        <ActivitySessionRow item={props.item} />
      </If>
      <If when={props.item().type === "error"}>
        <ActivityErrorRow item={props.item} />
      </If>
      <If when={props.item().type === "limit"}>
        <ActivityLimitRow
          item={props.item}
          providerName={props.providerName}
        />
      </If>
      <If when={props.item().type === "exited"}>
        <ActivityExitedRow item={props.item} />
      </If>
      <If when={props.item().type === "plan"}>
        <ActivityPlanRow item={props.item} />
      </If>
      <If when={props.item().type === "permission"}>
        <ActivityPermissionRow item={props.item} />
      </If>
    </View>
  );
}
