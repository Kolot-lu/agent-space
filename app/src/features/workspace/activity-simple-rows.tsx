import type { JSX } from "nsh";
import { Text, View } from "nsh";
import type { AttachmentCache } from "../../api";
import type { AttachmentDto } from "../../generated";
import { Icon } from "../../ui";
import { copyableMessageText } from "./activity-copy";
import { ActivitySelectable } from "./activity-selectable";
import { limitTranscriptText } from "./limit-copy";
import { SentAttachments } from "./sent-attachments";
import type { TranscriptItem } from "./transcript";

export type ActivityItemProps = {
  readonly item: () => TranscriptItem;
  /** Provider display name for limit rows (from the agent model). */
  readonly providerName?: string;
  readonly attachmentCache?: AttachmentCache;
  readonly onOpenImage?: (item: AttachmentDto, src: string, at: number) => void;
};

function MonoSelectable(props: {
  readonly testID: string;
  readonly item: () => TranscriptItem;
  readonly textClass: string;
  readonly class?: string;
  readonly text: () => string;
}) {
  return (
    <ActivitySelectable
      testID={props.testID}
      class={props.class}
      messageText={() => copyableMessageText(props.item())}
    >
      <Text class={props.textClass}>{props.text}</Text>
    </ActivitySelectable>
  );
}

/** User message bubble (right-aligned). */
export function ActivityUserRow(props: ActivityItemProps) {
  const user = () => {
    const item = props.item();
    return item.type === "user" ? item : null;
  };
  return (
    <View class="items-end pl-10 gap-1.5">
      <If when={(user()?.text ?? "") !== ""}>
        <MonoSelectable
          testID={`activity-user-${props.item().id}`}
          item={props.item}
          textClass="font-mono text-[12px] leading-[18px] text-term-fg"
          class="max-w-full rounded-[10px] border border-term-line bg-term-fill px-3 py-2.5"
          text={() => user()?.text ?? ""}
        />
      </If>
      <If
        when={
          (user()?.attachments.length ?? 0) > 0 && props.attachmentCache != null
        }
      >
        <SentAttachments
          ids={user()?.attachments ?? []}
          cache={props.attachmentCache!}
          testID={`activity-user-att-${props.item().id}`}
          onOpenImage={(item, src) =>
            props.onOpenImage?.(item, src, user()?.at ?? 0)
          }
        />
      </If>
    </View>
  );
}

/** Dim thought / reasoning line. */
export function ActivityThoughtRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-thought-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-term-dim"
      text={() => {
        const item = props.item();
        return item.type === "thought" ? item.text : "";
      }}
    />
  );
}

/** Agent started marker. */
export function ActivityStartedRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-started-${props.item().id}`}
      messageText={() => copyableMessageText(props.item())}
    >
      <DimText text="Started" />
    </ActivitySelectable>
  );
}

/** Session closed to free memory (moon), or reopened (refresh). */
export function ActivitySessionRow(props: ActivityItemProps) {
  const closed = () => {
    const item = props.item();
    return item.type === "session" && item.closed;
  };
  const text = () => {
    const item = props.item();
    return item.type === "session" ? item.text : "";
  };
  return (
    <IconNote testID={`activity-session-${props.item().id}`} text={text}>
      <If
        when={closed()}
        else={<Icon name="refresh" size={12} color="term-dim" decorative />}
      >
        <Icon name="moon" size={12} color="term-dim" decorative />
      </If>
    </IconNote>
  );
}

/** Agent error line. */
export function ActivityErrorRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-error-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-s-fail"
      text={() => {
        const item = props.item();
        return item.type === "error" ? item.message : "";
      }}
    />
  );
}

/** Muted provider-limit note (design clock row). */
export function ActivityLimitRow(props: ActivityItemProps) {
  const text = () => {
    const item = props.item();
    if (item.type !== "limit") {
      return "";
    }
    return limitTranscriptText({
      providerName: props.providerName ?? "Provider",
      kind: item.kind,
      resetsAt: item.resetsAt,
    });
  };
  return (
    <IconNote testID={`activity-limit-${props.item().id}`} text={text}>
      <Icon name="clock" size={12} color="term-dim" decorative />
    </IconNote>
  );
}

/** Agent exited marker with optional exit code. */
export function ActivityExitedRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-exited-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-term-dim"
      text={() => {
        const item = props.item();
        if (item.type !== "exited") {
          return "";
        }
        return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
      }}
    />
  );
}

/** Pending permission request highlight. */
export function ActivityPermissionRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-permission-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-s-perm"
      class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg"
      text={() => {
        const item = props.item();
        if (item.type !== "permission") {
          return "";
        }
        const title =
          item.toolTitle != null && item.toolTitle !== ""
            ? item.toolTitle
            : "tool";
        return `Waiting for your approval · ${title}`;
      }}
    />
  );
}

/** Plan entries list. */
export function ActivityPlanRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-plan-${props.item().id}`}
      class="gap-0.5"
      messageText={() => copyableMessageText(props.item())}
    >
      <View class="gap-0.5">
        <Text class="font-mono text-[12px] leading-[18px] text-term-dim">Plan</Text>
        <Each
          of={(() => {
            const item = props.item();
            return item.type === "plan" ? item.entries : [];
          })()}
        >
          {(entry) => (
            <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
              [{entry().status}] {entry().content}
            </Text>
          )}
        </Each>
      </View>
    </ActivitySelectable>
  );
}

/** Muted mono line after a small glyph (limit and session notes). */
function IconNote(props: {
  readonly testID: string;
  readonly text: () => string;
  readonly children: JSX.Element;
}) {
  return (
    <ActivitySelectable testID={props.testID} messageText={props.text}>
      <View class="flex-row items-start gap-1.5">
        {props.children}
        <Text class="flex-1 font-mono text-[12px] leading-[18px] text-term-dim">
          {props.text}
        </Text>
      </View>
    </ActivitySelectable>
  );
}

function DimText(props: { readonly text: string }) {
  return (
    <Text class="font-mono text-[12px] leading-[18px] text-term-dim">{props.text}</Text>
  );
}
