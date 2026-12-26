// The Raw prompt tab's two columns: each row's line before and after trimming, the name of each part's source where it
// starts, rows drawn in blocks, and the side a phone shows.
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { PromptColumns, type DiffRow } from "./PromptColumns";

const diff = (rows: DiffRow[]) => ({ beforeCharacters: 0, afterCharacters: 0, rows });

test("colours cut lines on the left and added ones on the right, with a gap where a side has no line", () => {
  const rows: DiffRow[] = [
    { kind: "same", before: "kept", after: "kept", source: "A" },
    { kind: "cut", before: "cut" },
    { kind: "added", after: "added", source: "A" },
    { kind: "changed", before: "old", after: "new", source: "A" },
  ];
  const { container } = render(<PromptColumns diff={diff(rows)} />);
  const cells = [...container.querySelectorAll(".prompt-block .prompt-row")].map((r) => [...r.children].map((c) => `${c.className}|${c.textContent}`));
  expect(cells).toEqual([
    ["prompt-before|kept", "prompt-after|Akept"],
    ["prompt-before cut|cut", "prompt-after gap|"],
    ["prompt-before gap|", "prompt-after added|added"],
    ["prompt-before cut|old", "prompt-after added|new"],
  ]);
});

test("names a part's source only where it differs from the one before", () => {
  const rows: DiffRow[] = [
    { kind: "same", before: "1", after: "1", source: "A" },
    { kind: "same", before: "2", after: "2", source: "A" },
    { kind: "cut", before: "3" },
    { kind: "same", before: "4", after: "4", source: "A" },
    { kind: "same", before: "5", after: "5", source: "B" },
    { kind: "same", before: "6", after: "6", source: "A" },
  ];
  const { container } = render(<PromptColumns diff={diff(rows)} />);
  const labels = [...container.querySelectorAll(".prompt-block .prompt-after")].map((a) => a.querySelector(".prompt-source")?.textContent ?? null);
  expect(labels).toEqual(["A", null, null, null, "B", "A"]);
});

test("draws the rows in blocks of 200, in order", () => {
  const rows: DiffRow[] = Array.from({ length: 401 }, (_, n) => ({ kind: "same", before: String(n), after: String(n) }));
  const { container } = render(<PromptColumns diff={diff(rows)} />);
  const blocks = [...container.querySelectorAll(".prompt-block")].map((b) => b.querySelectorAll(".prompt-row").length);
  expect(blocks).toEqual([200, 200, 1]);
  const befores = [...container.querySelectorAll(".prompt-block .prompt-before")].map((b) => b.textContent);
  expect(befores).toEqual(rows.map((r) => r.before));
  expect(render(<PromptColumns diff={diff([])} />).container.querySelectorAll(".prompt-block")).toHaveLength(0);
});

test("shows the side after trimming on a phone until Before is picked", () => {
  const { container } = render(<PromptColumns diff={diff([])} />);
  const columns = container.querySelector(".prompt-columns")!;
  expect(columns.className).toBe("prompt-columns showing-after");
  expect(screen.getByRole("button", { name: "After" }).getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("button", { name: "Before" }).getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(screen.getByRole("button", { name: "Before" }));
  expect(columns.className).toBe("prompt-columns showing-before");
  expect(screen.getByRole("button", { name: "Before" }).getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "After" }));
  expect(columns.className).toBe("prompt-columns showing-after");
  expect(container.querySelector(".prompt-titles")!.textContent).toBe("Before trimmingAfter trimming");
});
