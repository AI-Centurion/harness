import { describe, expect, it } from "vitest";
import { blockOf } from "./PrList";
import { type FolderPr } from "./folderPr";

const row = (number: number, depth: number) => ({ pr: { number } as FolderPr, depth });

describe("blockOf", () => {
  const rows = [row(1, 0), row(2, 1), row(3, 2), row(4, 0)];

  it("puts the descendants of an expanded pull request in its block, ending at the last one", () => {
    const blocks = blockOf(rows, (p) => p.number === 1);
    expect(blocks.map((b) => b.inBlock)).toEqual([true, true, true, false]);
    expect(blocks.map((b) => b.underExpanded)).toEqual([false, true, true, false]);
    expect(blocks.map((b) => b.ends)).toEqual([false, false, true, false]);
  });

  it("has no block when nothing is expanded, and a block of one for a childless expanded row", () => {
    expect(blockOf(rows, () => false).some((b) => b.inBlock)).toBe(false);
    expect(blockOf(rows, (p) => p.number === 4)[3]).toEqual({ underExpanded: false, inBlock: true, ends: true });
  });

  it("starts a block at an expanded child under a collapsed parent", () => {
    const blocks = blockOf(rows, (p) => p.number === 2);
    expect(blocks.map((b) => b.inBlock)).toEqual([false, true, true, false]);
  });
});
