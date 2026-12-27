import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { prCache } from "../util";
import { backend, calls, folder, pr, panel, settle, prErrors } from "./SessionPanel.helpers";

test("a pull request gone from the list is cleaned up after, and its note shows until dismissed", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  prCache.set(a, [
    pr(1),
    pr(2, { state: "MERGED" }),
    pr(3),
    pr(4, { involved: false }),
    pr(5),
    pr(6),
    pr(7),
  ]);
  const conflict = { number: 9, title: "Nine", headRefName: "b9", baseRefName: "main" };
  backend({
    pull_requests: ({ cwd }) => (cwd === a ? [pr(3), pr(7, { state: "MERGED" })] : []),
    clean_up_merged: ({ number }) => {
      if (number === 1) return { note: "could not delete branch b1", conflicts: [conflict] };
      if (number === 5) return null;
      if (number === 7) return { note: "", conflicts: [] };
      throw "clean-up failed";
    },
  });
  panel({ cwds: [a, b] });
  expect(await screen.findByText("alpha #1: could not delete branch b1")).toBeTruthy();
  await waitFor(() => expect(prErrors()).toEqual(["alpha clean-up failed"]));
  expect(calls("clean_up_merged")).toEqual([
    { cwd: a, number: 1 },
    { cwd: a, number: 5 },
    { cwd: a, number: 6 },
    { cwd: a, number: 7 },
  ]);
  expect(calls("add_finishing_item")).toEqual([{ cwd: a, kind: "conflict", number: 9, title: "Nine", branch: "b9", note: "" }]);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByText("alpha #1: could not delete branch b1")).toBeNull();
});

test("several merge notes dismiss one at a time", async () => {
  const cwd = folder("r");
  prCache.set(cwd, [pr(1), pr(2)]);
  backend({ clean_up_merged: ({ number }) => ({ note: `note ${number}`, conflicts: [] }) });
  panel({ cwds: [cwd] });
  await screen.findByText("#2: note 2");
  fireEvent.click(screen.getAllByRole("button", { name: "Dismiss" })[1]);
  expect(screen.getByText("#1: note 1")).toBeTruthy();
  expect(screen.queryByText("#2: note 2")).toBeNull();
});

test("my or my agents' pull requests with failed checks or a conflict add one item each per head commit", async () => {
  const cwd = folder("r");
  localStorage.setItem("checksTold", "{}");
  backend({
    pull_requests: () => [
      pr(1, { mine: true, headRefOid: "h1", checks: { state: "failed", failing: ["lint", "test"] } }),
      pr(2, { mine: true, headRefOid: "h2", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["build"] } }),
      pr(3, { mine: false, headRefOid: "h3", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(4, { mine: true, mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(5, { mine: true, headRefOid: "h5", state: "MERGED", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(6, { mine: true, headRefOid: "h6", checks: { state: "passed", failing: [] } }),
      // Opened by an agent as a bot account, so not mine on GitHub.
      pr(7, { mine: false, involved: false, agentProject: "p", headRefOid: "h7", checks: { state: "failed", failing: ["e2e"] } }),
    ],
  });
  const first = panel({ cwds: [cwd] });
  await screen.findByText("#1 b1");
  const items = [
    { cwd, kind: "checks", number: 1, title: "Title 1", branch: "b1", note: "lint, test" },
    { cwd, kind: "conflict", number: 2, title: "Title 2", branch: "b2", note: "" },
    { cwd, kind: "checks", number: 2, title: "Title 2", branch: "b2", note: "build" },
    { cwd, kind: "checks", number: 7, title: "Title 7", branch: "b7", note: "e2e" },
  ];
  expect(calls("add_finishing_item")).toEqual(items);
  expect(JSON.parse(localStorage.getItem("checksTold")!)).toMatchObject({ [`${cwd}\n1`]: "h1", [`${cwd}\n2`]: "h2" });
  expect(JSON.parse(localStorage.getItem("conflictsTold")!)).toMatchObject({ [`${cwd}\n2`]: "h2" });
  first.unmount();
  // The same head commits again: nothing new. A pull request gone from the list leaves the record.
  backend({ pull_requests: () => [pr(2, { mine: true, headRefOid: "h2", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["build"] } })] });
  panel({ cwds: [cwd] });
  await screen.findByText("#2 b2");
  await settle();
  expect(calls("add_finishing_item")).toEqual(items);
  const told = JSON.parse(localStorage.getItem("checksTold")!);
  expect(told[`${cwd}\n2`]).toBe("h2");
  expect(`${cwd}\n1` in told).toBe(false);
});

test("a failing add_finishing_item shows in the queue's error line, and a failing localStorage is ignored", async () => {
  const cwd = folder("r");
  const setItem = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, k: string, v: string) {
    if (k === "checksTold" || k === "pullRequests") throw new Error("quota");
    setItem.call(this, k, v);
  });
  backend({
    pull_requests: () => [pr(1, { mine: true, headRefOid: "h1", checks: { state: "failed", failing: ["lint"] } })],
    add_finishing_item: () => {
      throw "no queue";
    },
  });
  try {
    panel({ cwds: [cwd], queue: true });
    await screen.findByText("#1 b1");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The failed checks on #1 could not be queued for fixing: no queue");
    expect(calls("add_finishing_item")).toHaveLength(1);
  } finally {
    vi.mocked(Storage.prototype.setItem).mockRestore();
  }
});

test("cached pull requests show at once, before the folder answers", async () => {
  const cwd = folder("r");
  prCache.set(cwd, [pr(8)]);
  backend({ pull_requests: () => new Promise(() => {}) });
  panel({ cwds: [cwd] });
  expect(await screen.findByText("#8 b8")).toBeTruthy();
});
