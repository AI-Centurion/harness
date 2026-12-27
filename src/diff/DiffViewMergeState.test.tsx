import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { QUEUE_LINK, QUEUE_LINK_EVENT, type QueueItem } from "../util";
import { backend, calls, later, prd, worker, view, button, status } from "./DiffView.helpers";

test("a merged pull request shows read-only", async () => {
  backend({ pull_request_diff: () => prd({ state: "MERGED", reviewRequested: true }) });
  view({ workers: [worker(7)] });
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("#5 Add things");
  expect(status()).toEqual(["Merged into main"]);
  for (const name of ["Merge", "Review ▾", "Request changes", /^Open the log of/]) expect(screen.queryByRole("button", { name })).toBeNull();
  expect(button("Open on GitHub")).toBeTruthy();
});

test("a closed pull request shows read-only", async () => {
  backend({ pull_request_diff: () => prd({ state: "CLOSED", mine: false }) });
  view();
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("#5 Add things");
  expect(status()).toEqual(["Closed"]);
  expect(screen.queryByRole("button", { name: "Review ▾" })).toBeNull();
});

test("with auto-merge on, says GitHub will merge it, and Cancel turns auto-merge off", async () => {
  const off = later();
  backend({ pull_request_diff: () => prd({ autoMergeRequest: {} }), disable_auto_merge: () => off.promise });
  view();
  expect(await screen.findByText("GitHub will merge this when its checks pass.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Merge" })).toBeNull();
  fireEvent.click(button("Cancel"));
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("disable_auto_merge")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => off.reject("not allowed"));
  expect(screen.getByText("not allowed")).toBeTruthy();
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test("auto-merge cancelled without an error reloads with no error", async () => {
  backend({ pull_request_diff: () => prd({ autoMergeRequest: {} }), disable_auto_merge: () => null });
  const { container } = view();
  fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  expect(container.querySelector(".error")).toBeNull();
});

test("a clean pull request offers Merge with nothing blocking it", async () => {
  const { container } = view();
  const merge = (await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement;
  expect(merge.disabled).toBe(false);
  expect(screen.queryByRole("button", { name: "Update branch" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Merge when checks pass" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Ready for review" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Resolve conflicts" })).toBeNull();
  expect(container.querySelector(".actions > span.muted:not([role])")).toBeNull();
});

test.each([
  [{ isDraft: true }, "Draft"],
  [{ mergeable: "CONFLICTING" }, "Has conflicts"],
  [{ mergeStateStatus: "DIRTY" }, "Has conflicts"],
  [{ mergeStateStatus: "BLOCKED", mergeBlock: "rule" }, "Blocked by branch rules"],
  [{ mergeStateStatus: "BLOCKED", mergeBlock: "workflow_scope" }, "The GitHub login may lack permission to merge workflow changes. Run gh auth refresh -h github.com -s workflow"],
  [{ mergeStateStatus: "BLOCKED", mergeBlock: "unknown" }, "GitHub reports the merge as blocked"],
  // A view saved before the reason was read.
  [{ mergeStateStatus: "BLOCKED" }, "GitHub reports the merge as blocked"],
])("%o blocks Merge with %s", async (over, why) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  expect(((await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(why)).toBeTruthy();
});

test("a code-quality item blocks Merge and links to its item", async () => {
  const opened = vi.fn();
  addEventListener(QUEUE_LINK_EVENT, opened);
  view({ workers: [worker(9, { deklonk: 12, state: "queued" } as Partial<QueueItem>)] });
  expect(((await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText("Waiting for its code quality ticket")).toBeTruthy();
  fireEvent.click(button("Open #12"));
  expect((opened.mock.calls[0][0] as CustomEvent).detail).toBe(`${QUEUE_LINK}12`);
  removeEventListener(QUEUE_LINK_EVENT, opened);
});

test("Ready for review marks a draft ready and reloads, showing a failure", async () => {
  const ready = later();
  backend({ pull_request_diff: () => prd({ isDraft: true }), ready_pull_request: () => ready.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Ready for review" }));
  expect((button("Marking ready…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("ready_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => ready.reject("not yours"));
  expect(screen.getByText("not yours")).toBeTruthy();
  expect((button("Ready for review") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

const HELD = "Automatic merge held: the description shows no screenshot of the interface change and gives no valid reason";

test("a pull request held for its screenshots says why and offers no auto-merge", async () => {
  backend({ pull_request_diff: () => prd({ lacksScreenshots: true, autoMergeAllowed: true, mergeStateStatus: "BLOCKED", mergeBlock: "rule", checks: { state: "pending", failing: [] } }) });
  view();
  expect(await screen.findByText(HELD)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Merge when checks pass" })).toBeNull();
});

test("the hold shows beside Merge and beside GitHub's auto-merge, and on no other pull request", async () => {
  for (const over of [{}, { autoMergeRequest: {} }]) {
    backend({ pull_request_diff: () => prd({ lacksScreenshots: true, ...over }) });
    const { unmount } = view();
    expect(await screen.findByText(HELD)).toBeTruthy();
    if (!("autoMergeRequest" in over)) expect((button("Merge") as HTMLButtonElement).disabled).toBe(false);
    unmount();
  }
  for (const over of [{ lacksScreenshots: false }, { lacksScreenshots: true, state: "MERGED" }]) {
    backend({ pull_request_diff: () => prd(over) });
    const { unmount } = view();
    await screen.findByRole("heading", { level: 2 });
    expect(screen.queryByText(HELD)).toBeNull();
    unmount();
  }
});
