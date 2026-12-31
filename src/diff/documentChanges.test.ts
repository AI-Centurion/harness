import { expect, test } from "vitest";
import { compareDocuments, parseDocument, shownBlocks, textBeforeChanges } from "./documentChanges";
import { documentParts } from "./documentParts";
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
