import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, later, prd, file, view, button } from "./DiffView.helpers";
import { FileDocument } from "./FileDocument";
import { type DiffFile, type DiffLine } from "./types";

const openDocument = async (path: RegExp) => {
  await screen.findByText(/Add things/);
  fireEvent.click(button(path).parentElement!.querySelector<HTMLButtonElement>('[role="switch"]')!);
};

const rows = (n: number) => Array.from({ length: n }, (_, i) => `| row${i + 1} | ${i + 1} |`);
// A README with a long table, its row 7 changed from 6 to 7, a reference link and text added at the end.
const head = ["# Read me", "", "Intro with a [link][docs].", "", "## Table", "", "| Name | Value |", "|---|---|", ...rows(12).map((r) => (r === "| row7 | 7 |" ? "| row7 | seven |" : r)), "", "Old ![Logo](logo.png) words.", "", "Added at the end, see [the docs][docs].", "", "[docs]: https://example.com/docs", ""].join("\n");
const lines: DiffLine[] = [
  { kind: "hunk", text: "@@ -14,3 +14,3 @@" },
  { kind: "ctx", text: " | row6 | 6 |", old: 14, new: 14 },
  { kind: "del", text: "-| row7 | 7 |", old: 15 },
  { kind: "add", text: "+| row7 | seven |", new: 15 },
  { kind: "ctx", text: " | row8 | 8 |", old: 16, new: 16 },
  { kind: "hunk", text: "@@ -22,2 +22,4 @@" },
  { kind: "add", text: "+Added at the end, see [the docs][docs].", new: 24 },
  { kind: "add", text: "+", new: 25 },
];

test("a document shows its changed rows under the table's header, with the unchanged rest folded", async () => {
  backend({ pull_request_diff: () => prd({ files: [file({ path: "README.md", lines })] }), pull_request_text: () => head });
  const { container } = view();
  await openDocument(/README\.md/);
  await screen.findByText("Added at the end, see", { exact: false });
  const document = container.querySelector(".diff-document")!;
  const cells = (selector: string) => [...document.querySelectorAll(selector)].map((r) => r.textContent);
  expect(calls("pull_request_file_diff")).toEqual([]);
  expect(cells("thead tr")).toEqual(["NameValue"]);
  expect(cells("tbody tr")).toEqual(["row66", "row77", "row7seven", "row88"]);
  expect(cells("tr.document-removed")).toEqual(["row77"]);
  expect(cells("tr.document-added")).toEqual(["row7seven"]);
  // The nearest heading above the change shows; a reference link defined elsewhere still links.
  expect(cells("h2")).toEqual(["Table"]);
  expect(document.querySelector<HTMLAnchorElement>("ins.document-added a")!.href).toBe("https://example.com/docs");
  expect(cells(".document-fold")).toEqual(["Show 2 unchanged lines", "Show 6 unchanged lines", "Show 4 unchanged lines"]);
  fireEvent.click(screen.getByText("Show 6 unchanged lines"));
  expect(cells("tbody tr").slice(0, 3)).toEqual(["row11", "row22", "row33"]);
  expect(cells("thead tr")).toEqual(["NameValue"]);
});

test("a removed block is struck through, and shows its images as their alt text", async () => {
  const removed: DiffLine[] = [{ kind: "hunk", text: "@@ -1,3 +1,1 @@" }, { kind: "del", text: "-Gone ![Old logo](old.png) text.", old: 1 }, { kind: "del", text: "-", old: 2 }];
  backend({ pull_request_diff: () => prd({ files: [file({ path: "a.md", lines: removed })] }), pull_request_text: () => "Kept." });
  const { container } = view();
  await openDocument(/a\.md/);
  expect((await screen.findByText("Gone Old logo text.")).closest("del.document-removed")).toBeTruthy();
  expect(container.querySelector("img")).toBeNull();
  expect(calls("pull_request_file_image")).toEqual([]);
});

test("a document with no change that shows says so; a new one shows in full", async () => {
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "same.md" }), file({ path: "new.md", status: "added", lines: [{ kind: "add", text: "+# New", new: 1 }] })] }),
    pull_request_text: ({ path }) => (path === "same.md" ? "# Same\n\nText." : "# New"),
  });
  const { container } = view();
  await openDocument(/same\.md/);
  expect(await screen.findByText("No change shows in the document.")).toBeTruthy();
  expect(screen.getByText("Show 2 unchanged lines")).toBeTruthy();
  await openDocument(/new\.md/);
  expect((await screen.findByText("New")).closest("ins")).toBeNull();
  expect(container.querySelectorAll(".document-added")).toHaveLength(0);
  expect(container.querySelector('[data-anchor="new.md"] .document-note')).toBeNull();
});

test("a capped diff is loaded whole before the comparison", async () => {
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "long.md", lines: lines.slice(0, 7), left: 1 })] }),
    pull_request_text: () => head,
    pull_request_file_diff: () => ({ file: file({ path: "long.md", lines }) }),
  });
  view();
  await openDocument(/long\.md/);
  expect(await screen.findByText("seven")).toBeTruthy();
  expect(calls("pull_request_file_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: "long.md" }]);
});

test("without the whole diff, or with one that does not fit, the whole document shows with a note", async () => {
  backend({ pull_request_text: () => "# Whole\n\nText." });
  const source = { cwd: "/src/widgets", head: "aaa", base: "main" };
  const capped = render(<FileDocument f={file({ path: "a.md", left: 3 }) as DiffFile} source={source} />);
  expect(await screen.findByText("This diff is too long to compare here, so this is the whole document.")).toBeTruthy();
  expect(screen.getByText("Text.")).toBeTruthy();
  expect(calls("pull_request_file_diff")).toEqual([]);
  capped.unmount();
  render(<FileDocument f={file({ path: "a.md", lines: [{ kind: "add", text: "+Other", new: 1 }] }) as DiffFile} source={source} />);
  expect(await screen.findByText("The diff does not match the file at the head commit, so this is the whole document.")).toBeTruthy();
});

test("a capped diff says while it loads, why it could not, and when the pull request no longer changes the file", async () => {
  const whole = later<{ file: unknown }>();
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "a.md", left: 3 }), file({ path: "b.md", left: 3 }), file({ path: "c.md", left: 3 })] }),
    pull_request_text: () => "Text.",
    pull_request_file_diff: ({ path }) => (path === "a.md" ? whole.promise : path === "b.md" ? Promise.reject("Too big") : { file: null }),
  });
  view();
  await openDocument(/a\.md/);
  expect(await screen.findByText("Loading…")).toBeTruthy();
  await openDocument(/b\.md/);
  expect(await screen.findByText("Could not load the diff: Too big")).toBeTruthy();
  await openDocument(/c\.md/);
  expect(await screen.findByText("The pull request no longer changes this file.")).toBeTruthy();
});

test("a file whose diff becomes capped after its text has loaded waits for the whole diff", async () => {
  const whole = later<{ file: unknown }>();
  backend({ pull_request_text: () => "Text.", pull_request_file_diff: () => whole.promise });
  const source = { cwd: "/src/widgets", head: "aaa", base: "main", number: 5 };
  const { rerender } = render(<FileDocument f={file({ path: "a.md" }) as DiffFile} source={source} />);
  expect(await screen.findByText("No change shows in the document.")).toBeTruthy();
  rerender(<FileDocument f={file({ path: "a.md", left: 3 }) as DiffFile} source={source} />);
  expect(screen.getByText("Loading…")).toBeTruthy();
});
