import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { IssuesGroup } from "./IssuesGroup";
import { dropIssue } from "./issues";

let n = 0;
let project = "";
const row = (number: number, repo = "org/one") => ({ number, title: `Issue ${number}`, url: `https://github.com/${repo}/issues/${number}-${n}` });

function backend(lists: Record<string, unknown>) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: any) => {
    if (cmd !== "list_issues") return undefined;
    const answer = lists[a.cwd];
    if (typeof answer === "string") throw answer;
    return answer;
  }) as typeof invoke);
}

beforeEach(() => {
  n++;
  project = `issues${n}`;
  localStorage.clear();
  vi.mocked(invoke).mockClear();
});

const settle = () => act(async () => {});

test("lists each GitHub folder's triage issues once per repository, under the repository's name", async () => {
  backend({ "/a": [row(1), row(2)], "/c": [row(9, "org/two")] });
  const onView = vi.fn();
  render(<IssuesGroup project={project} folderRepos={{ "/a": "org/one", "/b": "org/one", "/c": "org/two" }} open rowKey="project" view={{ session: "project", issue: 2, cwd: "/a" }} onView={onView} />);
  await settle();
  expect(vi.mocked(invoke).mock.calls.map(([, a]) => (a as { cwd: string }).cwd)).toEqual(["/a", "/c"]);
  expect(screen.getByText("org/one")).toBeTruthy();
  expect(screen.getByText("org/two")).toBeTruthy();
  expect(screen.getByRole("button", { name: "#2 Issue 2" }).getAttribute("aria-current")).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "#9 Issue 9" }));
  expect(onView).toHaveBeenCalledWith({ session: "project", issue: 9, cwd: "/c", label: "Issue 9" });
});

test("an issue two folders both list keeps one row per folder across refreshes", async () => {
  const shared = row(5);
  backend({ "/a": [shared], "/fork": [shared] });
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  const props = { project, folderRepos: { "/a": "org/one", "/fork": "me/fork" }, open: true, rowKey: "project", view: null, onView: () => {} };
  const { rerender } = render(<IssuesGroup {...props} />);
  await settle();
  rerender(<IssuesGroup {...props} />);
  await settle();
  expect(screen.getAllByRole("button", { name: "#5 Issue 5" })).toHaveLength(2);
  expect(errors).not.toHaveBeenCalled();
  errors.mockRestore();
});

test("a dropped issue leaves the list at once, and one repository has no heading", async () => {
  backend({ "/a": [row(1), row(2)] });
  render(<IssuesGroup project={project} folderRepos={{ "/a": "org/one" }} open rowKey="project" view={null} onView={() => {}} />);
  await settle();
  expect(screen.queryByText("org/one")).toBeNull();
  act(() => dropIssue(row(1).url));
  expect(screen.queryByText("#1 Issue 1")).toBeNull();
  expect(screen.getByText("#2 Issue 2")).toBeTruthy();
});

test("shows the error of a list that failed", async () => {
  backend({ "/a": "gh: not logged in" });
  render(<IssuesGroup project={project} folderRepos={{ "/a": "org/one" }} open rowKey="project" view={null} onView={() => {}} />);
  expect(await screen.findByText("gh: not logged in")).toBeTruthy();
});

test("shows nothing and asks nothing without a GitHub folder", async () => {
  const { container } = render(<IssuesGroup project={project} folderRepos={{}} open rowKey="project" view={null} onView={() => {}} />);
  await settle();
  expect(container.textContent).toBe("");
  expect(invoke).not.toHaveBeenCalled();
});
