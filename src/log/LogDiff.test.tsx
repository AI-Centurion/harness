import { expect, test } from "vitest";
import { edit, logOf } from "./log.helpers";

// Each row of the diffs shown: its kind, old line number, new line number and text.
const diffRows = () =>
  [...document.querySelectorAll(".log-diff tr")].map((tr) => [tr.className, ...[...tr.children].map((td) => td.textContent)].join("|"));

test("an edit's hunk shows its header and numbers each line on the side it is on", async () => {
  await logOf([edit("1", [{ oldStart: 3, oldLines: 2, newStart: 3, newLines: 3, lines: [" a", "-b", "+c", "+d"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -3,2 +3,3 @@", "ctx|3|3| a", "del|4||-b", "add||4|+c", "add||5|+d"]);
  expect(document.querySelector(".log-diff-more")).toBeNull();
});

test("a hunk built from an edit's arguments has no header and no line numbers", async () => {
  await logOf([edit("1", [{ lines: ["+x", "-y", " z"] }])]);
  expect(diffRows()).toEqual(["add|||+x", "del|||-y", "ctx||| z"]);
});

test("a hunk with an old start only numbers the old side, with no header", async () => {
  await logOf([edit("1", [{ oldStart: 7, lines: [" a", "+b", "-c"] }])]);
  expect(diffRows()).toEqual(["ctx|7|| a", "add|||+b", "del|8||-c"]);
});

test("a hunk with a new start only numbers the new side, and its header shows what it has", async () => {
  await logOf([edit("1", [{ newStart: 2, newLines: 1, lines: [" a", "-b", "+c"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -undefined,undefined +2,1 @@", "ctx||2| a", "del|||-b", "add||3|+c"]);
});

test("the hunks of one edit follow each other, each numbered from its own start", async () => {
  await logOf([edit("1", [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 1, lines: ["-a", "+b"] }, { oldStart: 9, oldLines: 1, newStart: 9, newLines: 1, lines: [" c"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -1,1 +1,1 @@", "del|1||-a", "add||1|+b", "hunk|||@@ -9,1 +9,1 @@", "ctx|9|9| c"]);
});

test("a diff of 200 lines shows them all", async () => {
  await logOf([edit("1", [{ lines: Array.from({ length: 200 }, (_, i) => `+${i}`) }])]);
  expect(diffRows()).toHaveLength(200);
  expect(document.querySelector(".log-diff-more")).toBeNull();
});

test("a diff of more than 200 lines shows the first 200 and counts the rest", async () => {
  await logOf([edit("1", [{ newStart: 1, newLines: 202, lines: Array.from({ length: 202 }, (_, i) => `+${i}`) }])]);
  const rows = diffRows();
  expect(rows).toHaveLength(200);
  expect(rows[0]).toBe("hunk|||@@ -undefined,undefined +1,202 @@");
  expect(rows[199]).toBe("add||199|+198");
  expect(document.querySelector(".log-diff-more")!.textContent).toBe("… 3 more lines");
});

test("only the log's newest tool call shows its diff", async () => {
  await logOf([edit("1", [{ lines: ["+old"] }]), edit("2", [{ lines: ["+new"] }])]);
  expect(diffRows()).toEqual(["add|||+new"]);
});
