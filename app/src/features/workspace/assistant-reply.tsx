import { View, colorScheme, openUrl, token } from "nsh";
import { TextView } from "nsh/base";
import { hasSecretMask, SecretMaskLine, wrapSecretMasks } from "../secrets";
import { ActivitySelectable } from "./activity-selectable";
import { annotateTermSyntax } from "./term-syntax";

export type AssistantReplyProps = {
  /** Markdown body of the assistant reply (grouped chunks). */
  readonly markdown: () => string;
  /** True while more chunks may still arrive for this reply. */
  readonly streaming: () => boolean;
  readonly testID?: string;
};

/**
 * Single reply-body renderer for Feed and agent chat: nsh TextView with the
 * app's type scale on the terminal feed surface. Streaming uses
 * `options.streaming` so open syntax stays readable and only the last block
 * is rebuilt.
 *
 * Selection and the Copy / Copy message menu come from {@link ActivitySelectable}
 * (same as other row kinds). TextView itself is not `selectable` so it joins
 * the outer selection and does not swallow right-clicks into its own menu.
 *
 * The Feed log is always `term-bg`. Part chrome uses `term-line` / `term-fill`.
 * Links use `term-link` (readable on the dark panel in both appearances).
 * In light appearance, fenced code is annotated with absolute `hl-*` colours
 * (Allsum's dark-panel palette) so highlighting stays vivid on `term-bg`;
 * dark appearance keeps TextView's built-in highlighter.
 */
export function AssistantReply(props: AssistantReplyProps) {
  const rawMarkdown = (): string => props.markdown();
  const sourceMarkdown = (): string =>
    looksLikeMarkdown(rawMarkdown())
      ? wrapSecretMasks(rawMarkdown())
      : rawMarkdown();
  const useTermSyntax = (): boolean => colorScheme() === "light";
  const replyDocument = () => {
    if (!useTermSyntax()) {
      return null;
    }
    return annotateTermSyntax(
      TextView.parse(sourceMarkdown(), { streaming: props.streaming() }),
    );
  };
  return (
    <ActivitySelectable
      testID={props.testID}
      class="min-w-0 max-w-full overflow-hidden"
      messageText={sourceMarkdown}
    >
      <If when={hasSecretMask(rawMarkdown()) && !looksLikeMarkdown(rawMarkdown())}>
        <SecretMaskLine text={rawMarkdown} />
      </If>
      <If when={!hasSecretMask(rawMarkdown()) || looksLikeMarkdown(rawMarkdown())}>
      <TextView
        markdown={useTermSyntax() ? null : sourceMarkdown()}
        document={replyDocument()}
        options={{ streaming: props.streaming() }}
        codeBlockActions={[{ id: "copy" }]}
        contextMenu={[]}
        class="min-w-0 gap-1.5 text-[12px] leading-[18px] text-term-fg"
        classes={REPLY_CLASSES}
        styles={{
          // Bound primary on the link element wins over `classes`; pin the
          // term-panel accent so light appearance stays readable on term-bg.
          link: {
            color: token("term-link"),
            textDecorationColor: token("term-link"),
          },
        }}
        streamingCaret={
          props.streaming() ? (
            <View class="ml-0.5 h-[14px] w-[2px] rounded-sm bg-term-link" />
          ) : undefined
        }
        onLinkPress={({ url }) => {
          if (url.startsWith("#")) {
            return;
          }
          void openUrl(url).catch(() => undefined);
        }}
      />
      </If>
    </ActivitySelectable>
  );
}

function looksLikeMarkdown(text: string): boolean {
  return /(?:^|\n)(?:#{1,6} |\* |- |\d+\. |> |```)/.test(text) || text.includes("**");
}

/**
 * Part styles on the always-dark term surface: term-* fills/borders (not
 * appearance-flipping surface/line). Links use `term-link` so they stay
 * readable on the panel in light appearance too.
 */
const REPLY_CLASSES = {
  root: "min-w-0",
  paragraph: "text-[12px] leading-[18px] text-term-fg",
  heading: "font-semibold text-term-fg first:mt-0",
  heading1: "text-[14px] leading-[20px] mt-2",
  heading2: "text-[13px] leading-[18px] mt-2",
  heading3: "text-[12px] leading-[18px] mt-1.5",
  heading4: "text-[12px] leading-[18px] mt-1.5",
  heading5: "text-[12px] leading-[18px] mt-1",
  heading6: "text-[12px] leading-[18px] mt-1",
  strong: "font-semibold text-term-fg",
  emphasis: "italic text-term-fg",
  link: "text-term-link underline",
  code: "font-mono text-[11px] leading-[16px] text-term-fg bg-term-fill border border-term-line rounded-(--radius-kbd) px-1",
  codeBlock:
    "min-w-0 max-w-full rounded-(--radius-panel) border border-term-line bg-term-fill overflow-hidden",
  codeBlockScroll: "min-w-0",
  codeBlockCode: "font-mono text-[11px] leading-[16px] text-term-fg p-2",
  codeBlockHeader: "px-2 pt-1.5",
  list: "gap-0.5",
  listItem: "text-[12px] leading-[18px] text-term-fg",
  listMarker: "text-term-dim",
  listItemContent: "min-w-0",
  blockquote: "border-l-2 border-term-line pl-2.5 text-term-dim",
  table: "min-w-0 max-w-full",
  tableScroll: "min-w-0",
  tableGrid: "border border-term-line rounded-(--radius)",
  tableHead: "bg-term-fill",
  tableRow: "border-t border-term-line",
  tableCell: "px-2 py-1 text-[12px] leading-[18px] text-term-fg border-term-line",
  tableHeaderCell: "text-term-dim font-semibold",
  taskMarkerChecked: "text-s-done",
} as const;
