import { screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { DiffView } from "../diff";
import { backend, calls, chat, fail, file, later, on, prd, view } from "./DiffView.helpers";

const saved = prd({ title: "Saved title", files: [file({ path: "saved.txt", from: "saved.txt" })], reviewers: [{ login: "ann", name: null, state: "APPROVED" }], mergeStateStatus: "BLOCKED", mergeBlock: { kind: "review" }, lacksScreenshots: true });
// What `pull_request_status` gives: the fields of one `gh pr view` call.
const quick = (over: Record<string, unknown> = {}) => {
  const { number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, autoMergeRequest, checks } = prd({ title: "Quick title", ...over });
  return { number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, mergeStateStatus: "CLEAN", autoMergeRequest, checks, ...over };
};
const heading = () => screen.getByRole("heading", { level: 2 });
const mergeButton = () => screen.queryByRole("button", { name: "Merge" });

test("asks for the quick status on opening and shows the saved view as checking until it answers", async () => {
  const status = later();
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => saved, pull_request_status: () => status.promise });
  view();
  await screen.findByText(/Saved title/);
  expect(calls("pull_request_status")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  expect(screen.getByText("Checking…").className).toBe("pr-state checking");
  expect(heading().getAttribute("aria-busy")).toBe("true");
  expect(mergeButton()).toBeNull();
  expect(screen.queryByRole("button", { name: /Request changes/ })).toBeNull();
  expect(screen.getByText("saved.txt")).toBeTruthy();
  status.resolve(quick());
  expect(await screen.findByText(/Quick title/)).toBeTruthy();
  expect(heading().getAttribute("aria-busy")).toBeNull();
  expect(screen.queryByText("Checking…")).toBeNull();
});

test("lays a quick answer at the saved head over the saved view and keeps its files", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => saved, pull_request_status: () => quick() });
  view();
  expect(await screen.findByText(/Quick title/)).toBeTruthy();
  expect(screen.getByText("Ready to merge")).toBeTruthy();
  expect(screen.getByText("saved.txt")).toBeTruthy();
  expect(screen.getByText("1 file changed")).toBeTruthy();
  expect(screen.getByText(/ann/)).toBeTruthy();
  expect(mergeButton()).toBeTruthy();
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("shows the files as loading while the quick answer has another head, until the full fetch brings them", async () => {
  const full = later();
  backend({ pull_request_diff: () => full.promise, saved_pull_request_diff: () => saved, pull_request_status: () => quick({ headRefOid: "bbb", mergeStateStatus: "BLOCKED" }) });
  view();
  expect(await screen.findByText(/Quick title/)).toBeTruthy();
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect(screen.queryByText("saved.txt")).toBeNull();
  expect(screen.queryByText(/file changed/)).toBeNull();
  expect(screen.queryByText(/ann/)).toBeNull();
  expect(screen.queryByText(/screenshot/i)).toBeNull();
  expect(screen.getByText("Blocked")).toBeTruthy();
  expect(mergeButton()).toBeNull();
  full.resolve(prd({ title: "Full title", headRefOid: "bbb", files: [file({ path: "new.txt", from: "new.txt" })] }));
  expect(await screen.findByText("new.txt")).toBeTruthy();
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(mergeButton()).toBeTruthy();
});

test("shows a pull request merged since it was saved as merged, without merge buttons", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => saved, pull_request_status: () => quick({ state: "MERGED" }) });
  view();
  expect(await screen.findByText("Merged into main")).toBeTruthy();
  expect(mergeButton()).toBeNull();
});

test("ignores a quick answer that comes after the full fetch", async () => {
  const status = later();
  backend({ saved_pull_request_diff: () => saved, pull_request_status: () => status.promise });
  view();
  await screen.findByText(/Add things/);
  status.resolve(quick());
  await status.promise;
  await waitFor(() => expect(heading().textContent).toBe("#5 Add things"));
});

test("ignores a failed quick call, an empty one and one for another pull request", async () => {
  for (const answer of [fail("x"), () => null, () => quick({ number: 6 })]) {
    backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => saved, pull_request_status: answer });
    const { unmount } = view();
    await screen.findByText(/Saved title/);
    await waitFor(() => expect(calls("pull_request_status").length).toBeGreaterThan(0));
    expect(screen.getByText("Checking…")).toBeTruthy();
    unmount();
  }
});

test("ignores a quick answer for the folder it was asked in once another folder is shown", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => saved, pull_request_status: (a: { cwd: string }) => (a.cwd === "/src/widgets" ? quick() : new Promise(() => {})) });
  const { rerender } = view();
  expect(await screen.findByText(/Quick title/)).toBeTruthy();
  rerender(<DiffView project="p" name="widgets" cwd="/src/gadgets" number={5} workers={[]} multi={false} chat={chat} {...on} />);
  expect(await screen.findByText("Checking…")).toBeTruthy();
});

test("with nothing saved, a quick answer alone shows nothing but Loading", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), pull_request_status: () => quick() });
  view();
  await waitFor(() => expect(calls("pull_request_status")).toHaveLength(1));
  await waitFor(() => expect(calls("saved_pull_request_diff")).toHaveLength(1));
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect(screen.queryByText(/Quick title/)).toBeNull();
});
