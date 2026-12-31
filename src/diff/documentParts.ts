import type { List, Nodes, Root, RootContent, Table } from "mdast";
import { type BlockChange, type ParsedDocument } from "./documentChanges";

// A stretch of the compared document: shown blocks as one parse tree to render, or unchanged blocks folded away,
// `lines` long in the source. `start` is the index of its first block, which names a fold to open.
export type DocumentPart = { start: number; folded: false; tree: Root } | { start: number; folded: true; lines: number };

// The document's stretches: each run of unchanged blocks that do not show is a fold, shown once its start is in `opened`.
export function documentParts(changes: BlockChange[], shown: boolean[], opened: Set<number>, definitions: ParsedDocument["definitions"]): DocumentPart[] {
  const parts: DocumentPart[] = [];
  const unfolded: BlockChange[] = [];
  let unfoldedStart = 0;
  const endUnfolded = () => {
    if (unfolded.length) parts.push({ start: unfoldedStart, folded: false, tree: treeOf(unfolded.splice(0), definitions) });
  };
  for (let start = 0, end = 0; start < changes.length; start = end) {
    while (end < changes.length && shown[end] === shown[start]) end++;
    const stretch = changes.slice(start, end);
    if (shown[start] || opened.has(start)) {
      if (!unfolded.length) unfoldedStart = start;
      unfolded.push(...stretch);
    } else {
      endUnfolded();
      parts.push({ start, folded: true, lines: stretch.reduce((sum, c) => sum + c.block.lines, 0) });
    }
  }
  endUnfolded();
  return parts;
}

// One parse tree of `changes`: rows of one table share a table under its header, items of one list share a list
// numbered from the first, and every definition is there for links to resolve.
export function treeOf(changes: BlockChange[], definitions: ParsedDocument["definitions"]): Root {
  const children: RootContent[] = [];
  let group: { node: Table | List; container: Table | List } | null = null;
  for (const change of changes) {
    const { container, index } = change.block;
    const node = marked(change);
    if (!container) {
      children.push(node);
      group = null;
      continue;
    }
    const continues = group && index > 0 && group.container.type === container.type && (container.type === "table" || container.ordered === (group.container as List).ordered);
    if (!group || !continues) {
      group = { node: emptyContainer(container, index), container };
      children.push(group.node);
    }
    (group.node.children as RootContent[]).push(node);
  }
  return { type: "root", children: [...children, ...definitions] };
}

// A copy of `container` with none of its children, from child `index` on: a table keeps its header row.
function emptyContainer(container: Table | List, index: number): Table | List {
  if (container.type === "table") return { ...container, children: index > 0 ? [container.children[0]] : [] };
  return { ...container, start: container.ordered ? (container.start ?? 1) + index : container.start, children: [] };
}

// A changed block marked with a class: a row or item itself, any other block in an `ins` or `del` around it. A
// removed block shows its images as their alt text, as they may be gone at the head commit.
function marked({ status, block }: BlockChange): RootContent {
  if (status === "same") return block.node;
  const node = status === "removed" ? withAltText(block.node) : block.node;
  const className = [`document-${status}`];
  if (node.type === "tableRow" || node.type === "listItem") return { ...node, data: { ...node.data, hProperties: { className } } } as RootContent;
  return { type: "documentChange", data: { hName: status === "added" ? "ins" : "del", hProperties: { className } }, children: [node] } as unknown as RootContent;
}

function withAltText<T extends Nodes>(node: T): T {
  if (node.type === "image" || node.type === "imageReference") return { type: "text", value: node.alt ?? "" } as T;
  if ("children" in node) return { ...node, children: node.children.map((child) => withAltText(child)) };
  return node;
}
