import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { QUEUE_ERROR_EVENT } from "../util";
import { backend, calls, fail, later, prd, on, view, button, conflict } from "./DiffView.helpers";

test("Merge asks to confirm; Cancel and Escape go back", async () => {
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  expect(button("Squash and merge into main")).toBeTruthy();
  expect(document.activeElement).toBe(button("Cancel"));
  expect(document.querySelector(".confirm")!.textContent).toBe("Squash and merge into mainCancel");
  fireEvent.click(button("Cancel"));
  expect(button("Merge")).toBeTruthy();
  fireEvent.click(button("Merge"));
  fireEvent.keyDown(button("Cancel"), { key: "Enter" });
  expect(button("Squash and merge into main")).toBeTruthy();
  fireEvent.keyDown(button("Cancel"), { key: "Escape" });
  expect(button("Merge")).toBeTruthy();
  expect(calls("cancel_wait_to_merge")).toEqual([]);
});

test.each([
  [{ checks: { state: "failed", failing: ["lint"] } }, " Checks are failing.", "Squash and merge into main"],
  [{ checks: { state: "pending", failing: [] }, mergeStateStatus: "BEHIND" }, " Checks are still running.", "Update, then squash and merge"],
  [{ checks: { state: "pending", failing: [] } }, "", "Squash and merge into main when checks pass"],
  [{ checks: { state: "passed", failing: [] }, mergeStateStatus: "BEHIND" }, "", "Update, then squash and merge"],
])("the confirm step for %o", async (over, note, label) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /^(Merge|Update and merge)$/ }));
  expect(document.querySelector(".confirm")!.textContent).toBe(`${note}${label}Cancel`);
});

test("Squash and merge merges, queues the conflicts it found, and shows the merged note until closed", async () => {
  const merged = later<unknown>();
  backend({ merge_pull_request: () => merged.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main"));
  expect((button("Merging…") as HTMLButtonElement).disabled).toBe(true);
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("merge_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  await act(async () =>
    merged.resolve({ reviewer: "Reviewer said ok.", note: "Could not delete the branch.", conflicts: [{ number: 8, title: "Other", headRefName: "other", baseRefName: "main" }] }),
  );
  expect(screen.getByText(/This pull request was merged\./).textContent).toBe("This pull request was merged. Reviewer said ok. Could not delete the branch. Close");
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "conflict", number: 8, title: "Other", branch: "other", note: "" }]);
  await act(() => new Promise((r) => setTimeout(r, 3100)));
  expect(on.onMerged).not.toHaveBeenCalled();
  fireEvent.click(button("Close"));
  expect(on.onMerged).toHaveBeenCalledTimes(1);
}, 10000);

// The errors reported to the queue's error line while `run` runs.
async function queueErrors(run: () => Promise<void>) {
  const errors: string[] = [];
  const reported = (e: Event) => errors.push((e as CustomEvent<string>).detail);
  addEventListener(QUEUE_ERROR_EVENT, reported);
  try {
    await run();
  } finally {
    removeEventListener(QUEUE_ERROR_EVENT, reported);
  }
  return errors;
}

test("a conflict item a merge cannot queue shows why in the queue's error line", async () => {
  backend({ merge_pull_request: () => ({ reviewer: "", note: "", conflicts: [conflict] }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  const errors = await queueErrors(async () => {
    fireEvent.click(button("Squash and merge into main"));
    await screen.findByText(/This pull request was merged\./);
    await act(async () => {});
  });
  expect(errors).toEqual(["The conflict on #8 could not be queued for fixing: db locked"]);
});

test("a conflict item an update and merge cannot queue shows why in the queue's error line", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "merged", conflicts: [conflict] }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  const errors = await queueErrors(async () => {
    fireEvent.click(button("Update, then squash and merge"));
    await screen.findByText(/This pull request was merged\./);
    await act(async () => {});
  });
  expect(errors).toEqual(["The conflict on #8 could not be queued for fixing: db locked"]);
});

test("a merge with no note goes back to the terminal after three seconds", async () => {
  backend({ merge_pull_request: () => ({ reviewer: "", note: "", conflicts: [] }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  vi.useFakeTimers();
  fireEvent.click(button("Squash and merge into main"));
  await act(async () => {});
  expect(screen.getByText(/This pull request was merged\./).textContent).toBe("This pull request was merged.  ");
  expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
  act(() => vi.advanceTimersByTime(2999));
  expect(on.onMerged).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(1));
  expect(on.onMerged).toHaveBeenCalledTimes(1);
});

test("a failed merge shows why and puts the focus back on Merge", async () => {
  backend({ merge_pull_request: fail("checks failing") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main"));
  expect(await screen.findByText("checks failing")).toBeTruthy();
  expect(document.activeElement).toBe(button("Merge"));
});

test("merging while checks run waits for them, and Cancel stops the wait", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), wait_to_merge: () => null, cancel_wait_to_merge: fail("gone") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main when checks pass"));
  expect(await screen.findByText("Waiting for checks…")).toBeTruthy();
  expect(calls("wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5, afterHead: "" }]);
  fireEvent.click(button("Cancel"));
  expect(calls("cancel_wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  expect(document.activeElement).toBe(button("Merge"));
});

test("a wait that cannot start shows why", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), wait_to_merge: fail("busy") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main when checks pass"));
  expect(await screen.findByText("busy")).toBeTruthy();
  expect(document.activeElement).toBe(button("Merge"));
});
