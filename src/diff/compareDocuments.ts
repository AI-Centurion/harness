import { unified } from "unified";
import remarkParse from "remark-parse";
import remarkGfm from "remark-gfm";
import type { Definition, FootnoteDefinition, List, Root, RootContent, Table } from "mdast";
import { type DiffLine } from "./types";

// The file's text before the pull request: `head` with the diff's added lines taken out and its removed lines put back.
// Null when the diff does not fit `head`: a line it numbers is not where it says.
export function textBeforeChanges(head: string, lines: DiffLine[]): string | null {
  const rebuild: Rebuild = { headLines: head.split("\n"), before: [], next: 0 };
  for (const line of lines) {
    if (line.kind === "hunk") continue;
    const fits = line.kind === "del" ? putBackRemoved(rebuild, line) : passHeadLine(rebuild, line);
    if (!fits) return null;
  }
  takeUnchanged(rebuild, rebuild.headLines.length - rebuild.next);
  return rebuild.before.join("\n");
}

// The text before the changes as far as it is rebuilt, and `next`, the first head line not yet taken.
type Rebuild = { headLines: string[]; before: string[]; next: number };

// Takes the next `count` head lines as unchanged; false when there are not as many.
function takeUnchanged(rebuild: Rebuild, count: number) {
  if (count < 0 || rebuild.next + count > rebuild.headLines.length) return false;
  rebuild.before.push(...rebuild.headLines.slice(rebuild.next, (rebuild.next += count)));
  return true;
}

// Puts a removed line back where its old line number says; false when that place is already past.
function putBackRemoved(rebuild: Rebuild, line: DiffLine) {
  if (!takeUnchanged(rebuild, line.old! - 1 - rebuild.before.length)) return false;
  rebuild.before.push(line.text.slice(1));
  return true;
}

// Steps past the head line an added or unchanged line names, keeping an unchanged one; false when the line is not
// there in the head text, or an unchanged one is not at its old line number.
function passHeadLine(rebuild: Rebuild, line: DiffLine) {
  const text = line.text.slice(1);
  const at = line.new! - 1;
  if (rebuild.headLines[at] !== text || !takeUnchanged(rebuild, at - rebuild.next)) return false;
  rebuild.next++;
  if (line.kind === "ctx") {
    if (line.old! !== rebuild.before.length + 1) return false;
    rebuild.before.push(text);
  }
  return true;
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
  const [start, end] = countSharedEnds(before, after);
  const changes: BlockChange[] = after.slice(0, start).map((block) => ({ status: "same", block }));
  compareStretch(before.slice(start, before.length - end), after.slice(start, after.length - end), changes);
  return changes.concat(after.slice(after.length - end).map((block) => ({ status: "same", block })));
}

// How many blocks both documents share at the start, and how many of the rest at the end.
function countSharedEnds(before: Block[], after: Block[]): [number, number] {
  let start = 0;
  while (start < before.length && start < after.length && before[start].key === after[start].key) start++;
  let end = 0;
  while (end < before.length - start && end < after.length - start && before[before.length - 1 - end].key === after[after.length - 1 - end].key) end++;
  return [start, end];
}

// The differing middles of both documents, and how many blocks the old one from i and the new one from j share.
type Stretch = { before: Block[]; after: Block[]; shared: (i: number, j: number) => number };

// Adds to `changes` the blocks of the differing middles of both documents, in order.
function compareStretch(before: Block[], after: Block[], changes: BlockChange[]) {
  const stretch: Stretch = { before, after, shared: countShared(before, after) };
  let [i, j] = [0, 0];
  while (i < before.length || j < after.length) {
    const status = chooseNextStatus(stretch, i, j, changes.at(-1));
    changes.push({ status, block: status === "removed" ? before[i] : after[j] });
    if (status !== "added") i++;
    if (status !== "removed") j++;
  }
}

// For each i and j, how many blocks `before` from i and `after` from j share.
function countShared(before: Block[], after: Block[]) {
  const width = after.length + 1;
  const shared = new Uint32Array((before.length + 1) * width);
  const at = (i: number, j: number) => shared[i * width + j];
  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      shared[i * width + j] = before[i].key === after[j].key ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }
  return at;
}

// Whether the old block at i and the new one at j are the same, or which of them comes next.
function chooseNextStatus(stretch: Stretch, i: number, j: number, previous: BlockChange | undefined): BlockChange["status"] {
  const { before, after } = stretch;
  if (i < before.length && j < after.length && before[i].key === after[j].key) return "same";
  if (i === before.length) return "added";
  if (j === after.length) return "removed";
  return isRemovedFirst(stretch, i, j, previous) ? "removed" : "added";
}

// Whether the removed block at i goes before the added one at j: when it keeps more blocks shared, or as many and the
// added one does not go on the table or list of the block before.
function isRemovedFirst({ before, after, shared }: Stretch, i: number, j: number, previous: BlockChange | undefined) {
  const [sharedAfterRemoving, sharedAfterAdding] = [shared(i + 1, j), shared(i, j + 1)];
  if (sharedAfterRemoving > sharedAfterAdding) return true;
  if (sharedAfterRemoving < sharedAfterAdding) return false;
  return !continuesContainer(previous, after[j], before[i]);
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
