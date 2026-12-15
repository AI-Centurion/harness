// The sweep's store of each folder's pull requests: an answer older than the list it would replace, and a pull request
// Harness merged.
import { renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { makePr } from "../mock/fixtures";
import { forgetMergedPr, type Repo } from "../util";
import { dropMerged, storeSweep, type Swept, usePrSweep } from "./usePrSweep";

const pr = makePr;
const repo = (branch: string) => ({ worktrees: [{ path: "/wt", branch }], branches: [] }) as unknown as Repo;

test("a sweep answer replaces an older list and its working trees", () => {
  const swept: Swept = { "/a": { prs: [pr(1)], worktrees: [], at: 10 }, "/b": { prs: [], worktrees: [], at: 10 } };
  expect(storeSweep(swept, "/a", 20, [[pr(2)], repo("x")])).toEqual({
    "/a": { prs: [pr(2)], worktrees: [{ path: "/wt", branch: "x" }], at: 20 },
    "/b": swept["/b"],
  });
});

test("a sweep answer asked for before a newer list keeps that list, and takes the working trees", () => {
  const swept: Swept = { "/a": { prs: [], worktrees: [], at: 30 } };
  expect(storeSweep(swept, "/a", 20, [[pr(1)], repo("x")])).toEqual({ "/a": { prs: [], worktrees: [{ path: "/wt", branch: "x" }], at: 30 } });
});

test("a folder the sweep found nothing in leaves the store", () => {
  expect(storeSweep({ "/a": { prs: [pr(1)], worktrees: [], at: 10 } }, "/a", 20, null)).toEqual({});
  expect(storeSweep({}, "/a", 20, [[pr(1)], repo("x")])).toEqual({ "/a": { prs: [pr(1)], worktrees: [{ path: "/wt", branch: "x" }], at: 20 } });
});

test("a merged pull request leaves its folder's list, which is then newer than any sweep answer asked for before", () => {
  vi.spyOn(Date, "now").mockReturnValue(50);
  try {
    const swept: Swept = { "/a": { prs: [pr(1), pr(2)], worktrees: [], at: 10 } };
    expect(dropMerged(swept, "/a", 1)).toEqual({ "/a": { prs: [pr(2)], worktrees: [], at: 50 } });
    expect(dropMerged(swept, "/b", 1)).toBe(swept);
  } finally {
    vi.restoreAllMocks();
  }
});

test("the sweep drops a pull request Harness merged until it stops listening", () => {
  const setSwept = vi.fn();
  const { unmount } = renderHook(() => usePrSweep({ projects: [], active: [], projectRows: () => [], setSwept }));
  forgetMergedPr("/a", 1);
  expect(setSwept).toHaveBeenCalledTimes(1);
  const update = setSwept.mock.calls[0][0] as (s: Swept) => Swept;
  expect(update({ "/a": { prs: [pr(1), pr(2)], worktrees: [], at: 0 } })["/a"].prs).toEqual([pr(2)]);
  unmount();
  forgetMergedPr("/a", 1);
  expect(setSwept).toHaveBeenCalledTimes(1);
});
