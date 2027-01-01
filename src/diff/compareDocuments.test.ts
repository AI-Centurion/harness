import { expect, test } from "vitest";
import { compareDocuments, parseDocument, shownBlocks, textBeforeChanges } from "./compareDocuments";
import { documentParts, treeOf } from "./documentParts";
import { type DiffLine } from "./types";

const head = ["# Title", "", "one", "two", "three", "four", "five", ""].join("\n");

test("the text before comes back from the head text and the diff's lines", () => {
  const lines: DiffLine[] = [
    { kind: "hunk", text: "@@ -1,4 +1,4 @@" },
    { kind: "del", text: "-# Old title", old: 1 },
    { kind: "add", text: "+# Title", new: 1 },
    { kind: "ctx", text: " ", old: 2, new: 2 },
    { kind: "hunk", text: "@@ -6,1 +6,2 @@" },
    { kind: "ctx", text: " four", old: 5, new: 6 },
    { kind: "del", text: "-gone", old: 6 },
    { kind: "add", text: "+five", new: 7 },
  ];
  // Line 5 of the head ("three") is an added line of the second hunk's gap, which the hunk gives back as old line 5.
  expect(textBeforeChanges(head, lines.slice(0, 4))).toBe(head.replace("# Title", "# Old title"));
  expect(textBeforeChanges(head, [{ kind: "add", text: "+three", new: 5 }])).toBe(["# Title", "", "one", "two", "four", "five", ""].join("\n"));
  expect(textBeforeChanges(head, [{ kind: "del", text: "-zero", old: 3 }])).toBe(["# Title", "", "zero", "one", "two", "three", "four", "five", ""].join("\n"));
});

test("a diff that does not fit the head text gives nothing back", () => {
  expect(textBeforeChanges(head, [{ kind: "add", text: "+other", new: 3 }])).toBeNull();
  expect(textBeforeChanges(head, [{ kind: "ctx", text: " one", old: 9, new: 3 }])).toBeNull();
  expect(textBeforeChanges(head, [{ kind: "add", text: "+x", new: 40 }])).toBeNull();
});

test("table rows and list items compare one by one; a changed block is removed then added", () => {
  const before = parseDocument("# T\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\n- x\n- y\n\nend\n");
  const after = parseDocument("# T\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 5 |\n\n- x\n- y\n- z\n\nend!\n");
  const changes = compareDocuments(before.blocks, after.blocks).map((c) => `${c.status} ${c.block.key.split("\n")[1]}`);
  expect(changes).toEqual(["same # T", "same | a | b |", "same | 1 | 2 |", "removed | 3 | 4 |", "added | 3 | 5 |", "same - x", "same - y", "added - z", "removed end", "added end!"]);
});

test("a change shows with one unchanged block either side and the heading above; the rest folds", () => {
  const blocks = (text: string) => parseDocument(text).blocks;
  const paragraphs = Array.from({ length: 6 }, (_, n) => `p${n}`);
  const changes = compareDocuments(blocks(["# H", ...paragraphs].join("\n\n")), blocks(["# H", ...paragraphs.map((p) => (p === "p3" ? "P3" : p))].join("\n\n")));
  const shown = shownBlocks(changes);
  expect(shown).toEqual([true, false, false, true, true, true, true, false]);
  const parts = documentParts({ changes, shown, definitions: [] }, new Set());
  expect(parts.map((p) => (p.folded ? `fold ${p.start}: ${p.lines}` : `shown ${p.start}`))).toEqual(["shown 0", "fold 1: 2", "shown 3", "fold 7: 1"]);
  expect(documentParts({ changes, shown, definitions: [] }, new Set([1])).map((p) => p.start)).toEqual([0, 7]);
});

test("removed lines numbered past the head text, or twice at one place, give nothing back", () => {
  expect(textBeforeChanges(head, [{ kind: "del", text: "-x", old: 40 }])).toBeNull();
  expect(textBeforeChanges(head, [{ kind: "del", text: "-x", old: 3 }, { kind: "del", text: "-y", old: 3 }])).toBeNull();
});

const partsHtml = (before: string, after: string) => {
  const [old, now] = [parseDocument(before), parseDocument(after)];
  const changes = compareDocuments(old.blocks, now.blocks);
  const [part] = documentParts({ changes, shown: changes.map(() => true), definitions: [...now.definitions, ...old.definitions] }, new Set());
  return part.folded ? null : part.tree;
};

test("shown items of an ordered list keep their numbers, and a new list starts at its first item", () => {
  const tree = partsHtml("1. a\n2. b\n3. c\n", "1. a\n2. b\n3. C\n\n- x\n")!;
  expect(tree.children.map((c) => [c.type, "ordered" in c ? c.ordered : null, "start" in c ? c.start : null, "children" in c ? c.children.length : 0])).toEqual([
    ["list", true, 1, 4],
    ["list", false, null, 1],
  ]);
  const later = treeOf(compareDocuments(parseDocument("1. a\n2. b\n3. c\n").blocks, parseDocument("1. a\n2. b\n3. C\n").blocks).slice(2), []);
  expect(later.children.map((c) => ("start" in c ? c.start : null))).toEqual([3]);
});

test("a run of removed blocks shares one box, and the added ones after it another", () => {
  const tree = partsHtml("a\n\nb\n", "c\n\nd\n")!;
  expect(tree.children.map((c) => [c.data?.hName, "children" in c ? c.children.length : 0])).toEqual([
    ["del", 2],
    ["ins", 2],
  ]);
});

test("a change with no heading above shows only its neighbours", () => {
  const blocks = (text: string) => parseDocument(text).blocks;
  expect(shownBlocks(compareDocuments(blocks("a\n\nb\n\nc\n\nd"), blocks("a\n\nB\n\nc\n\nd")))).toEqual([true, true, true, true, false]);
});

test("table rows shown without the first keep the table's header row", () => {
  const changes = compareDocuments(parseDocument("| a |\n|---|\n| 1 |\n").blocks, parseDocument("| a |\n|---|\n| 2 |\n").blocks);
  const [table] = treeOf(changes.slice(1), []).children;
  expect("children" in table && table.children.length).toBe(3);
});

test("a table shown from its first row has that row as its header, once", () => {
  const tree = partsHtml("| a |\n|---|\n| 1 |\n", "| A |\n|---|\n| 1 |\n")!;
  expect(tree.children.map((c) => ("children" in c ? c.children.length : 0))).toEqual([1, 2]);
});

test("a removed image, by link or reference, and one with no alt text, shows only its alt text", () => {
  const tree = partsHtml("![Logo](a.png) ![Ref][r] ![](b.png)\n\n[r]: c.png\n", "")!;
  expect(JSON.stringify(tree.children[0])).not.toContain('"image');
  expect(JSON.stringify(tree.children[0])).toContain('"value":"Ref"');
});

test("link and footnote definitions are not blocks, so a changed one changes nothing shown", () => {
  const before = parseDocument("See [a][r] and[^n].\n\n[r]: https://a.example\n\n[^n]: Old note.\n");
  const after = parseDocument("See [a][r] and[^n].\n\n[r]: https://b.example\n\n[^n]: New note.\n");
  expect(after.definitions.map((d) => d.type)).toEqual(["definition", "footnoteDefinition"]);
  expect(compareDocuments(before.blocks, after.blocks).map((c) => c.status)).toEqual(["same"]);
});

test("the comparison keeps the longest run of shared blocks wherever it starts", () => {
  const statuses = (before: string[], after: string[]) =>
    compareDocuments(parseDocument(before.join("\n\n")).blocks, parseDocument(after.join("\n\n")).blocks).map((c) => `${c.status} ${c.block.key.split("\n")[1]}`);
  expect(statuses(["a", "x"], ["y", "a"])).toEqual(["added y", "same a", "removed x"]);
  expect(statuses(["p", "a", "b", "q"], ["r", "a", "b", "s"])).toEqual(["removed p", "added r", "same a", "same b", "removed q", "added s"]);
  expect(statuses(["a", "b", "c", "x"], ["y", "a", "b", "c"])).toEqual(["added y", "same a", "same b", "same c", "removed x"]);
  expect(statuses(["x", "a", "b", "c"], ["a", "b", "c", "y"])).toEqual(["removed x", "same a", "same b", "same c", "added y"]);
  expect(statuses(["k", "a", "m", "b", "n"], ["a", "z", "b"])).toEqual(["removed k", "same a", "removed m", "added z", "same b", "removed n"]);
});

test("a change at the end shows only the block before it", () => {
  const blocks = (text: string) => parseDocument(text).blocks;
  expect(shownBlocks(compareDocuments(blocks("a\n\nb\n\nc\n\nd"), blocks("a\n\nb\n\nc\n\nD")))).toEqual([false, false, true, true, true]);
});

test("items of an ordered list and an unordered one go in separate lists", () => {
  const changes = compareDocuments([], parseDocument("1. a\n2. b\n\n- c\n- d\n").blocks);
  expect(treeOf([changes[1], changes[3]], []).children.map((c) => ("ordered" in c ? c.ordered : null))).toEqual([true, false]);
});

test("an added item at the very start, in place of a removed paragraph, comes after it", () => {
  expect(compareDocuments(parseDocument("x\n").blocks, parseDocument("- c\n").blocks).map((c) => c.status)).toEqual(["removed", "added"]);
});

// The longest common subsequence's length, the plain way.
const longestShared = (a: string[], b: string[]): number =>
  a.length === 0 || b.length === 0 ? 0 : a[0] === b[0] ? 1 + longestShared(a.slice(1), b.slice(1)) : Math.max(longestShared(a.slice(1), b), longestShared(a, b.slice(1)));

test("the comparison keeps as many shared blocks as any could, and each document's blocks in order", () => {
  let seed = 7;
  const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
  const letters = () => Array.from({ length: 1 + Math.floor(random() * 7) }, () => "abcd"[Math.floor(random() * 4)]);
  for (let run = 0; run < 150; run++) {
    const [before, after] = [letters(), letters()];
    const changes = compareDocuments(parseDocument(before.join("\n\n")).blocks, parseDocument(after.join("\n\n")).blocks);
    const text = (c: (typeof changes)[number]) => c.block.key.split("\n")[1];
    expect(changes.filter((c) => c.status === "same")).toHaveLength(longestShared(before, after));
    expect(changes.filter((c) => c.status !== "added").map(text)).toEqual(before);
    expect(changes.filter((c) => c.status !== "removed").map(text)).toEqual(after);
  }
});

test("a removed paragraph goes first when that keeps an item shared, even where the item would go on the list before", () => {
  const changes = compareDocuments(parseDocument("- a\n\np\n\n- z\n\nq\n").blocks, parseDocument("- a\n- z\n\nr\n").blocks);
  expect(changes.map((c) => `${c.status} ${c.block.key.split("\n")[1]}`)).toEqual(["same - a", "removed p", "same - z", "removed q", "added r"]);
});

test("an added item after a paragraph, in place of a removed paragraph, comes after it", () => {
  expect(compareDocuments(parseDocument("x\n\np\n").blocks, parseDocument("x\n\n- c\n").blocks).map((c) => c.status)).toEqual(["same", "removed", "added"]);
});

test("a removed item later in a stretch goes before the added item of the same kind of list", () => {
  const changes = compareDocuments(parseDocument("x\n\np\n\n- m\n- r\n").blocks, parseDocument("x\n\n- m\n- c\n").blocks);
  expect(changes.map((c) => `${c.status} ${c.block.key.split("\n")[1]}`)).toEqual(["same x", "removed p", "same - m", "removed - r", "added - c"]);
});
