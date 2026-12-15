// One file a branch changed, drawn by BranchFileDiff (diff.tsx) as the pull request page draws a file, with Tauri's back
// end mocked.
import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { BranchFileDiff } from "./diff";

const answer = (reply: (args: any) => unknown) =>
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => (cmd === "branch_file_diff" ? reply(args) : undefined)) as typeof invoke);
const calls = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "branch_file_diff").map(([, a]) => a);

const file = { path: "new.txt", from: "old.txt", status: "renamed", binary: false, add: 1, del: 0, lines: [{ kind: "add", text: "+hello", new: 1 }], left: 0 };

test("draws the file open under the branch and the base it is compared with", async () => {
  answer(() => ({ base: "main", head: "abc", file }));
  const { container } = render(<BranchFileDiff cwd="/r" branch="feat" path="new.txt" from="old.txt" />);
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("feat compared with main");
  expect(calls()).toEqual([{ cwd: "/r", branch: "feat", path: "new.txt", from: "old.txt" }]);
  expect(screen.getByLabelText("Changes to new.txt on feat")).toBeTruthy();
  expect(screen.getByRole("button", { name: /old\.txt → new\.txt/ }).getAttribute("aria-expanded")).toBe("true");
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+hello");
});

test("a file drawn in part says how many lines it leaves out, with no button to load them", async () => {
  answer(() => ({ base: "main", head: "abc", file: { ...file, left: 7 } }));
  render(<BranchFileDiff cwd="/r" branch="feat" path="new.txt" from="old.txt" />);
  expect(await screen.findByText("7 more lines not shown.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /more line/ })).toBeNull();
});

test("says when the branch no longer changes the file, and sends no old path for a file not renamed", async () => {
  answer(() => ({ base: "main", head: "abc", file: null }));
  render(<BranchFileDiff cwd="/r" branch="feat" path="a.txt" />);
  expect(await screen.findByText("This branch no longer changes a.txt.")).toBeTruthy();
  expect(calls()).toEqual([{ cwd: "/r", branch: "feat", path: "a.txt", from: null }]);
});

test("shows why the diff could not be read", async () => {
  answer(() => {
    throw "There is no branch feat here.";
  });
  render(<BranchFileDiff cwd="/r" branch="feat" path="a.txt" />);
  expect((await screen.findByText("There is no branch feat here.")).className).toBe("error");
});

test("drops an answer that arrives after it is gone", async () => {
  let reply!: (v: unknown) => void;
  let fail!: (e: unknown) => void;
  answer(({ path }) => new Promise((res, rej) => (path === "a.txt" ? (reply = res) : (fail = rej))));
  const first = render(<BranchFileDiff cwd="/r" branch="feat" path="a.txt" />);
  const second = render(<BranchFileDiff cwd="/r" branch="feat" path="b.txt" />);
  first.unmount();
  second.unmount();
  await act(async () => {
    reply({ base: "main", head: "abc", file: null });
    fail("late");
  });
  expect(screen.queryByText("late")).toBeNull();
  expect(screen.queryByText(/no longer changes/)).toBeNull();
});
