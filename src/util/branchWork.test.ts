import { expect, test } from "vitest";
import { type QueueItem } from "./queueTypes";
import { qualityItemOn } from "./branchWork";

const item = (id: number, over: Partial<QueueItem>) => ({ id, branch: null, deklonk: null, kind: null, merged_prs: [], ...over }) as unknown as QueueItem;
const on = (branch: string) => ({ branch }) as QueueItem["merged_prs"][number];

test("the pull request's own item names the code-quality item it waits for, before any item working on it", () => {
  const items = [item(1, { branch: "feat-a", deklonk: 9 }), item(2, { kind: "tests", merged_prs: [on("feat-a")] })];
  expect(qualityItemOn(items, "feat-a")).toBe(9);
});

test("each code-quality kind working on the branch counts; other kinds and other branches do not", () => {
  for (const kind of ["tests", "split", "mutation", "clean", "deklonk"]) expect(qualityItemOn([item(4, { kind, merged_prs: [on("feat-a")] })], "feat-a")).toBe(4);
  expect(qualityItemOn([item(5, { kind: "conflict", merged_prs: [on("feat-a")] })], "feat-a")).toBeNull();
  expect(qualityItemOn([item(6, { merged_prs: [on("feat-a")] })], "feat-a")).toBeNull();
  expect(qualityItemOn([item(7, { kind: "tests", merged_prs: [on("feat-b")] })], "feat-a")).toBeNull();
  expect(qualityItemOn([item(8, { branch: "feat-b", deklonk: 3 }), item(1, { branch: "feat-a" })], "feat-a")).toBeNull();
});
