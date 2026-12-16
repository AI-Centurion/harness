import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, folder, pr, panel } from "./SessionPanel.helpers";

test("Branches lists those without a pull request, with the folder's name when there are several", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => ({ worktrees: [], branches: cwd === a ? [{ name: "b1" }, { name: "loose" }] : [{ name: "b1" }] }),
    pull_requests: ({ cwd }) => (cwd === a ? [pr(1)] : []),
  });
  panel({ cwds: [a, b] });
  await screen.findByText("#1 b1");
  const rows = [...document.querySelectorAll("li.item.branch")];
  expect(rows.map((r) => [r.textContent, r.getAttribute("title")])).toEqual([
    ["alpha loose", "loose"],
    ["beta b1", "b1"],
  ]);
});

test("a branch shows the files it changed, in folders, and a file opens its diff", async () => {
  const cwd = folder("r");
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "feat" }, { name: "other" }] }),
    branch_changes: () => ({
      base: "main",
      files: [
        { path: "src/z.ts", from: "src/z.ts", status: "" },
        { path: "new.md", from: "old.md", status: "renamed" },
        { path: "src/a.ts", from: "src/a.ts", status: "added" },
      ],
    }),
  });
  const r = panel({ cwds: [cwd] });
  const show = await screen.findByRole("button", { name: "Show the files changed on feat" });
  expect(show.getAttribute("aria-expanded")).toBe("false");
  expect(show.title).toBe("Show the files changed on feat");
  fireEvent.click(show);
  expect(await screen.findByText("Loading…")).toBeTruthy();
  await screen.findByText("new.md");
  expect(calls("branch_changes")).toEqual([{ cwd, branch: "feat" }]);
  expect(screen.getByRole("button", { name: "Hide the files changed on feat" }).getAttribute("aria-expanded")).toBe("true");
  const tree = document.querySelector(".file-tree")!;
  expect([...tree.querySelectorAll("li")].map((li) => li.title)).toEqual(["src", "src/a.ts (added)", "src/z.ts", "new.md (renamed)"]);
  fireEvent.click(screen.getByText("src"));
  expect(screen.queryByText("a.ts")).toBeNull();
  fireEvent.click(screen.getByText("src"));
  fireEvent.click(screen.getByText("new.md"));
  expect(r.onView).toHaveBeenCalledWith({ session: "p", cwd, branch: "feat", file: "new.md", from: "old.md", label: "new.md on feat" });
  fireEvent.click(screen.getByText("a.ts"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", cwd, branch: "feat", file: "src/a.ts", from: undefined, label: "a.ts on feat" });
  const current = () => screen.getByText("a.ts").closest("button")!.getAttribute("aria-current");
  r.rerender({ session: "p", cwd, branch: "feat", file: "src/a.ts" });
  expect(current()).toBe("true");
  r.rerender({ session: "p", cwd, branch: "other", file: "src/a.ts" });
  expect(current()).toBeNull();
  r.rerender({ session: "p", cwd: folder("elsewhere"), branch: "feat", file: "src/a.ts" });
  expect(current()).toBeNull();
  r.rerender({ session: "q", cwd, branch: "feat", file: "src/a.ts" });
  expect(current()).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on feat" }));
  expect(screen.queryByText("new.md")).toBeNull();
});

test("a branch's files say when it changes none, or why they could not be read", async () => {
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "same" }, { name: "broken" }] }),
    branch_changes: ({ branch }) => {
      if (branch === "broken") throw "This repository has no base branch to compare with.";
      return { base: "main", files: [] };
    },
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files changed on same" }));
  expect(await screen.findByText("This branch changes no files.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show the files changed on broken" }));
  expect(await screen.findByText("This repository has no base branch to compare with.")).toBeTruthy();
});

test("a branch hidden before its files arrive drops the late answer", async () => {
  let answer!: (v: unknown) => void;
  let fail!: (e: unknown) => void;
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "a" }, { name: "b" }] }),
    branch_changes: ({ branch }) => new Promise((res, rej) => (branch === "a" ? (answer = res) : (fail = rej))),
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files changed on a" }));
  fireEvent.click(screen.getByRole("button", { name: "Show the files changed on b" }));
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on a" }));
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on b" }));
  await act(async () => {
    answer({ base: "main", files: [{ path: "x.ts", from: "x.ts", status: "" }] });
    fail("gone");
  });
  expect(screen.queryByText("x.ts")).toBeNull();
  expect(screen.queryByText("gone")).toBeNull();
});
