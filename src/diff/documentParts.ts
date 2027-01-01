import type { List, Nodes, Root, RootContent, Table } from "mdast";
import { type BlockChange, type ParsedDocument } from "./compareDocuments";

// A stretch of the compared document: shown blocks as one parse tree to render, or unchanged blocks folded away,
// `lines` long in the source. `start` is the index of its first block, which names a fold to open.
export type DocumentPart = { start: number; folded: false; tree: Root } | { start: number; folded: true; lines: number };

// Two documents compared: their blocks in order, which of them show unfolded, and the definitions links may refer to.
export type DocumentComparison = { changes: BlockChange[]; shown: boolean[]; definitions: ParsedDocument["definitions"] };

// The document's stretches: each run of unchanged blocks that do not show is a fold, shown once its start is in `opened`.
export function documentParts({ changes, shown, definitions }: DocumentComparison, opened: Set<number>): DocumentPart[] {
  const parts: DocumentPart[] = [];
  let unfolded: { start: number; changes: BlockChange[] } | null = null;
  const endUnfolded = () => {
    if (unfolded) parts.push({ start: unfolded.start, folded: false, tree: treeOf(unfolded.changes, definitions) });
    unfolded = null;
  };
  for (let start = 0, end; start < changes.length; start = end) {
    // Past the last block, `shown[end]` is undefined, which ends the stretch.
    end = start;
    while (shown[end] === shown[start]) end++;
    const stretch = changes.slice(start, end);
    if (shown[start] || opened.has(start)) {
      unfolded ??= { start, changes: [] };
      unfolded.changes.push(...stretch);
    } else {
      endUnfolded();
      parts.push({ start, folded: true, lines: stretch.reduce((sum, c) => sum + c.block.lines, 0) });
    }
  }
  endUnfolded();
  return parts;
}

// One parse tree of `changes`: rows of one table share a table under its header, items of one list share a list
// numbered from the first, a run of added or removed blocks shares one `ins` or `del`, and every definition is there
// for links to resolve.
export function treeOf(changes: BlockChange[], definitions: ParsedDocument["definitions"]): Root {
  const tree: TreeInProgress = { children: [], group: null, changeBox: null };
  for (const change of changes) {
    if (change.block.place) addRowOrItem(tree, change, change.block.place);
    else addBlock(tree, change);
  }
  return { type: "root", children: [...tree.children, ...definitions] };
}

// The top-level nodes so far, the table or list the last row or item went in (`node`, a copy of its `container`), and
// the `ins` or `del` the last added or removed block went in.
type TreeInProgress = {
  children: RootContent[];
  group: { node: Table | List; container: Table | List } | null;
  changeBox: { status: BlockChange["status"]; children: RootContent[] } | null;
};

// Adds a block that is no row or item: on its own when unchanged, else in the `ins` or `del` of the run it is part of.
function addBlock(tree: TreeInProgress, change: BlockChange) {
  const node = marked(change);
  tree.group = null;
  if (change.status === "same") {
    tree.children.push(node);
    tree.changeBox = null;
    return;
  }
  if (tree.changeBox?.status !== change.status) {
    tree.changeBox = { status: change.status, children: [] };
    tree.children.push(changeBoxNode(change.status, tree.changeBox.children));
  }
  tree.changeBox.children.push(node);
}

// Adds a row or item to the table or list the one before went in, when it follows on there, else to a new copy of its own.
function addRowOrItem(tree: TreeInProgress, change: BlockChange, { container, index }: NonNullable<BlockChange["block"]["place"]>) {
  const node = marked(change);
  tree.changeBox = null;
  const { group } = tree;
  const continues = group && index > 0 && group.container.type === container.type && (container.type === "table" || container.ordered === (group.container as List).ordered);
  if (!group || !continues) {
    tree.group = { node: emptyContainer(container, index), container };
    tree.children.push(tree.group.node);
  }
  (tree.group!.node.children as RootContent[]).push(node);
}

// An `ins` or `del` around added or removed blocks, with the class that marks them.
const changeBoxNode = (status: BlockChange["status"], children: RootContent[]) =>
  ({ type: "documentChange", data: { hName: status === "added" ? "ins" : "del", hProperties: { className: [`document-${status}`] } }, children }) as unknown as RootContent;

// A copy of `container` with none of its children, from child `index` on: a table keeps its header row.
function emptyContainer(container: Table | List, index: number): Table | List {
  if (container.type === "table") return { ...container, children: index > 0 ? [container.children[0]] : [] };
  return { ...container, start: container.ordered ? container.start! + index : container.start, children: [] };
}

// A changed row or item marked with a class; other blocks are marked by the `ins` or `del` they go in. A removed block
// shows its images as their alt text, as they may be gone at the head commit.
function marked({ status, block }: BlockChange): RootContent {
  if (status === "same") return block.node;
  const node = status === "removed" ? withAltText(block.node) : block.node;
  if (!block.place) return node;
  return { ...node, data: { ...node.data, hProperties: { className: [`document-${status}`] } } } as RootContent;
}

function withAltText<T extends Nodes>(node: T): T {
  if (node.type === "image" || node.type === "imageReference") return { type: "text", value: node.alt! } as T;
  if ("children" in node) return { ...node, children: node.children.map((child) => withAltText(child)) };
  return node;
}
