import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, fail, later, prd, worker, view, button, status } from "./DiffView.helpers";

test.each(["rule", "workflow_scope", "unknown", undefined] as const)("Merge when checks pass shows on a blocked pull request whose reason is %s", async (mergeBlock) => {
  backend({ pull_request_diff: () => prd({ autoMergeAllowed: true, mergeStateStatus: "BLOCKED", mergeBlock, checks: { state: "pending", failing: [] } }) });
  view();
  expect(await screen.findByRole("button", { name: "Merge when checks pass" })).toBeTruthy();
});

test("Merge when checks pass turns on auto-merge where branch rules hold the merge", async () => {
  const on = later();
  backend({
    pull_request_diff: () => prd({ autoMergeAllowed: true, mergeStateStatus: "BLOCKED", checks: { state: "pending", failing: [] } }),
    enable_auto_merge: () => on.promise,
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge when checks pass" }));
  expect((button("Turning on auto-merge…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("enable_auto_merge")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  await act(async () => on.reject("auto-merge is off"));
  expect(screen.getByText("auto-merge is off")).toBeTruthy();
  expect((button("Merge when checks pass") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test.each([
  { autoMergeAllowed: false, mergeStateStatus: "BLOCKED", checks: { state: "pending", failing: [] } },
  { autoMergeAllowed: true, mergeStateStatus: "CLEAN", checks: { state: "pending", failing: [] } },
  { autoMergeAllowed: true, mergeStateStatus: "BLOCKED", checks: { state: "passed", failing: [] } },
  { autoMergeAllowed: true, mergeStateStatus: "BLOCKED", isDraft: true, checks: { state: "pending", failing: [] } },
])("no auto-merge button for %o", async (over) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: "Merge when checks pass" })).toBeNull();
});

test("Update branch updates a branch behind its base, showing it is updating", async () => {
  const update = later();
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_pull_request_branch: () => update.promise });
  view();
  expect((await screen.findByRole("button", { name: "Update and merge" })).textContent).toBe("Update and merge");
  fireEvent.click(button("Update branch"));
  expect(status()).toEqual(["Updating the branch…"]);
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  expect(calls("update_pull_request_branch")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => update.reject("protected"));
  expect(screen.getByText("protected")).toBeTruthy();
  expect(button("Update and merge")).toBeTruthy();
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test("Resolve conflicts adds a conflict item once per head commit", async () => {
  const added = later();
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), add_finishing_item: () => added.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect((button("Resolve conflicts") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "conflict", number: 5, title: "Add things", branch: "feat-x", note: "", manual: true }]);
  await act(async () => added.resolve("added"));
  expect(status()).toContain("Added to the front of the queue.");
});

test.each([
  ["started", "Started the existing conflict item."],
  ["skipped", "An agent is already resolving its conflicts."],
  ["joined", "Sent to the agent working on its branch."],
])("Resolve conflicts says %s", async (answer, said) => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "DIRTY" }), add_finishing_item: () => answer });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText(said)).toBeTruthy();
});

test("Resolve conflicts that fails shows why and can be pressed again", async () => {
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText("db locked")).toBeTruthy();
  expect((button("Resolve conflicts") as HTMLButtonElement).disabled).toBe(false);
});

test("Resolve conflicts goes to the worker kept on the pull request while its checks run", async () => {
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), send_to_pane: () => null });
  view({ multi: true, workers: [worker(3, { state: "checks", worker_pane: null }), worker(4, { state: "working" }), worker(5, { state: "checks", worker_pane: "%55" })] });
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText("Sent to the agent working on it.")).toBeTruthy();
  expect(calls("send_to_pane")).toEqual([{ pane: "%55", text: "In pull request widgets #5 (Add things, branch feat-x): Resolve conflicts." }]);
  expect(calls("add_finishing_item")).toEqual([]);
});
