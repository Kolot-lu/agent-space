import type {
  TextViewBlock,
  TextViewDocument,
  TextViewListItem,
} from "nsh/base";
import { highlightCodeInlines } from "./lexer";

/**
 * Annotate fenced code blocks with absolute `textStyle` colours so they
 * read on `term-bg` in light appearance. Leaves unnamed fences alone
 * (plain `term-fg`).
 */
export function annotateTermSyntax(document: TextViewDocument): TextViewDocument {
  return {
    ...document,
    blocks: document.blocks.map(annotateBlock),
    footnotes: document.footnotes?.map((footnote) => ({
      ...footnote,
      children: footnote.children.map(annotateBlock),
    })),
  };
}

function annotateBlock(block: TextViewBlock): TextViewBlock {
  switch (block.type) {
    case "codeBlock": {
      if (block.language == null || block.language === "") {
        return block;
      }
      return {
        ...block,
        content: highlightCodeInlines(block.code),
      };
    }
    case "blockquote":
    case "details":
      return { ...block, children: block.children.map(annotateBlock) };
    case "list":
      return {
        ...block,
        items: block.items.map(annotateListItem),
      };
    case "custom": {
      if (block.children == null) {
        return block;
      }
      return { ...block, children: block.children.map(annotateBlock) };
    }
    default:
      return block;
  }
}

function annotateListItem(item: TextViewListItem): TextViewListItem {
  return { ...item, children: item.children.map(annotateBlock) };
}
