import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, fail, later, prd, view, button, status } from "./DiffView.helpers";

test("Update, then squash and merge that merges at once shows the merged screen", async () => {
  backend({
    pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }),
    update_and_merge: () => ({ state: "merged", note: "Done.", conflicts: [{ number: 8, title: "Other", headRefName: "other", baseRefName: "main" }] }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect(status()).toEqual(["Updating the branch…"]);
  expect(await screen.findByText(/This pull request was merged\. Done\./)).toBeTruthy();
  expect(calls("update_and_merge")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  expect(calls("add_finishing_item")).toHaveLength(1);
});

test("Update, then squash and merge with no note", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "merged" }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect((await screen.findByText(/This pull request was merged\./)).textContent).toBe("This pull request was merged.  ");
  expect(calls("add_finishing_item")).toEqual([]);
});

test("Update, then squash and merge that must wait says updating until the new head shows", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "wait" }), wait_to_merge: () => null });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  await waitFor(() => expect(calls("wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5, afterHead: "aaa" }]));
  await waitFor(() => expect(button("Cancel")).toBeTruthy());
  expect(status()).toEqual(["Updating the branch…"]);
});

test("Update, then squash and merge that only scheduled the merge reloads", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "scheduled" }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  expect(button("Update and merge")).toBeTruthy();
});

test("Update, then squash and merge that fails shows why", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: fail("cannot update") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect(await screen.findByText("cannot update")).toBeTruthy();
  expect(document.activeElement).toBe(button("Update and merge"));
});

test("opening on a merge still waiting shows it waiting, and a reload finds it merged", async () => {
  const pending = [{ state: "waiting" }, { state: "waiting" }, { state: "merged", reviewer: "LGTM from the reviewer." }];
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), pending_merge: () => pending.shift() });
  view();
  expect(await screen.findByText("Waiting for checks…")).toBeTruthy();
  expect(calls("pending_merge")[0]).toEqual({ cwd: "/src/widgets", number: 5 });
  // The waiting state polls every 5 seconds.
  await waitFor(() => expect(screen.getByText(/This pull request was merged\. LGTM from the reviewer\./)).toBeTruthy(), { timeout: 12000 });
}, 15000);

test("a wait still going when reloaded leaves a confirm step alone", async () => {
  const first = later<unknown>();
  backend({ pending_merge: () => first.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  await act(async () => first.resolve({ state: "waiting" }));
  expect(button("Squash and merge into main")).toBeTruthy();
});

test("opening on a merge that failed shows why", async () => {
  backend({ pending_merge: () => ({ state: "failed", error: "Required checks failed." }) });
  view();
  expect(await screen.findByText("Required checks failed.")).toBeTruthy();
  expect(button("Merge")).toBeTruthy();
});

test("a failed merge with no error shows no error line", async () => {
  backend({ pending_merge: () => ({ state: "failed" }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  await waitFor(() => expect(calls("pending_merge")).toHaveLength(1));
  await act(async () => {});
  expect(container.querySelector(".error")).toBeNull();
});

test("opening on a merge that finished shows the merged note", async () => {
  backend({ pending_merge: () => ({ state: "merged", note: "Branch kept." }) });
  view();
  expect((await screen.findByText(/This pull request was merged\./)).textContent).toBe("This pull request was merged. Branch kept. Close");
});

test("a pending-merge check that fails or finds nothing changes nothing", async () => {
  backend({ pending_merge: fail("db") });
  const { container, unmount } = view();
  await screen.findByRole("button", { name: "Merge" });
  await act(async () => {});
  expect(container.querySelector(".error")).toBeNull();
  unmount();
  backend({ pending_merge: () => ({ state: "other" }) });
  const second = view();
  await screen.findByRole("button", { name: "Merge" });
  await act(async () => {});
  expect(second.container.querySelector(".error")).toBeNull();
});
