import { unified } from "unified";
import remarkParse from "remark-parse";
import remarkGfm from "remark-gfm";
import type { Definition, FootnoteDefinition, List, Root, RootContent, Table } from "mdast";
import { type DiffLine } from "./types";

// The file's text before the pull request: `head` with the diff's added lines taken out and its removed lines put back.
// Null when the diff does not fit `head`: a line it numbers is not where it says.
export function textBeforeChanges(head: string, lines: DiffLine[]): string | null {
  const headLines = head.split("\n");
  const before: string[] = [];
  let next = 0; // The first head line not yet taken.
  const takeUnchanged = (count: number) => {
    if (count < 0 || next + count > headLines.length) return false;
    before.push(...headLines.slice(next, (next += count)));
    return true;
  };
  for (const line of lines) {
    if (line.kind === "hunk") continue;
    const text = line.text.slice(1);
    if (line.kind === "del") {
      if (!takeUnchanged(line.old! - 1 - before.length)) return null;
      before.push(text);
      continue;
    }
    const at = line.new! - 1;
    if (headLines[at] !== text || !takeUnchanged(at - next)) return null;
    next++;
    if (line.kind === "ctx") {
      if (line.old! !== before.length + 1) return null;
      before.push(text);
    }
  }
  takeUnchanged(headLines.length - next);
  return before.join("\n");
}

// One part of a document that shows on its own: a top-level block, or one row of a table or item of a list (`place`:
// the table or list, where it is child number `index`). `key` is its kind and source text, equal for equal blocks.
export type Block = { node: RootContent; key: string; lines: number; place?: { container: Table | List; index: number } };
export type ParsedDocument = { blocks: Block[]; definitions: (Definition | FootnoteDefinition)[] };

const parser = unified().use(remarkParse).use(remarkGfm);

// `text`'s blocks in order, and the link and footnote definitions they may refer to, which show nothing themselves.
export function parseDocument(text: string): ParsedDocument {
  const root = parser.parse(text) as Root;
  const blocks: Block[] = [];
  const definitions: ParsedDocument["definitions"] = [];
  const add = (node: RootContent, place?: Block["place"]) => {
    const { start, end } = node.position!;
    blocks.push({ node, place, key: `${node.type}\n${text.slice(start.offset, end.offset)}`, lines: end.line - start.line + 1 });
  };
  for (const node of root.children) {
    if (node.type === "definition" || node.type === "footnoteDefinition") definitions.push(node);
    else if (node.type === "table" || node.type === "list") node.children.forEach((child, index) => add(child, { container: node, index }));
    else add(node);
  }
  return { blocks, definitions };
}

// A block of the compared documents: in both (as it is in the new one), only in the new one, or only in the old one.
export type BlockChange = { status: "same" | "added" | "removed"; block: Block };

// The blocks of both documents in order, matched by the longest run of equal blocks they share; where a stretch
// differs, its removed blocks come before its added ones, except an added row or item that goes on the table or list
// of the block before it, where the removed block is no row or item.
export function compareDocuments(before: Block[], after: Block[]): BlockChange[] {
  let start = 0;
  while (start < before.length && start < after.length && before[start].key === after[start].key) start++;
  let [endBefore, endAfter] = [before.length, after.length];
  while (endBefore > start && endAfter > start && before[endBefore - 1].key === after[endAfter - 1].key) [endBefore, endAfter] = [endBefore - 1, endAfter - 1];
  const [n, m] = [endBefore - start, endAfter - start];
  // shared[i * (m + 1) + j]: how many blocks the old stretch from i and the new one from j share.
  const shared = new Uint32Array((n + 1) * (m + 1));
  const at = (i: number, j: number) => shared[i * (m + 1) + j];
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      shared[i * (m + 1) + j] = before[start + i].key === after[start + j].key ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }
  // Whether the removed block at i goes before the added one at j: when it keeps more blocks shared, or as many and
  // the added one does not go on the table or list of the block before.
  const removesFirst = (i: number, j: number) => {
    const [sharedAfterRemoving, sharedAfterAdding] = [at(i + 1, j), at(i, j + 1)];
    if (sharedAfterRemoving > sharedAfterAdding) return true;
    if (sharedAfterRemoving < sharedAfterAdding) return false;
    return !continuesContainer(changes.at(-1), after[start + j], before[start + i]);
  };
  const changes: BlockChange[] = after.slice(0, start).map((block) => ({ status: "same", block }));
  let [i, j] = [0, 0];
  while (i < n || j < m) {
    if (i < n && j < m && before[start + i].key === after[start + j].key) {
      changes.push({ status: "same", block: after[start + j++] });
      i++;
    } else if (i === n || (j < m && !removesFirst(i, j))) {
      changes.push({ status: "added", block: after[start + j++] });
    } else changes.push({ status: "removed", block: before[start + i++] });
  }
  return changes.concat(after.slice(endAfter).map((block) => ({ status: "same", block })));
}

// Whether `added` goes on the table or list of the `previous` block, where the `removed` block in its place does not.
const continuesContainer = (previous: BlockChange | undefined, added: Block, removed: Block) =>
  added.place !== undefined && previous?.status !== "removed" && previous?.block.place?.container === added.place.container && removed.place?.container.type !== added.place.container.type;

// Which blocks show unfolded: each change, the unchanged block either side of it, and the nearest heading above it.
export function shownBlocks(changes: BlockChange[]): boolean[] {
  const shown = changes.map((c) => c.status !== "same");
  let heading = -1;
  changes.forEach((change, i) => {
    if (change.status !== "same") {
      if (changes[i - 1]?.status === "same") shown[i - 1] = true;
      if (changes[i + 1]?.status === "same") shown[i + 1] = true;
      if (heading >= 0) shown[heading] = true;
    }
    if (change.block.node.type === "heading") heading = i;
  });
  return shown;
}
