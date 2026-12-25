import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { handlers, backend, calls, fail, prd, view, button, resizeBar, barObserver } from "./DiffView.helpers";

test("writes the pinned title and buttons' height to the page, again when it changes, and stops watching on close", async () => {
  const { unmount } = view();
  await screen.findByText(/Add things/);
  const page = screen.getByLabelText(/Changes in pull request/);
  const bar = document.querySelector<HTMLElement>(".pr-bar")!;
  expect(bar.contains(screen.getByRole("heading", { level: 2 }))).toBe(true);
  expect(bar.contains(button("Chat"))).toBe(true);
  expect(page.style.getPropertyValue("--pr-bar-height")).toBe("0px");
  expect(barObserver.observe).toHaveBeenCalledWith(bar);
  Object.defineProperty(bar, "offsetHeight", { value: 88 });
  resizeBar();
  expect(page.style.getPropertyValue("--pr-bar-height")).toBe("88px");
  unmount();
  expect(barObserver.disconnect).toHaveBeenCalled();
});

test("shows Loading until the pull request answers", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}) });
  view();
  expect(screen.getByText("Loading…")).toBeTruthy();
  await waitFor(() => expect(calls("saved_pull_request_diff")).toEqual([{ cwd: "/src/widgets", number: 5 }]));
});

test("shows the error when the first fetch fails", async () => {
  backend({ pull_request_diff: fail("no such pull request") });
  view();
  expect(await screen.findByText("no such pull request")).toBeTruthy();
  expect(calls("pull_request_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: undefined, id: undefined }]);
});

test("shows the saved view until the fetch answers, and a failed saved view changes nothing", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => prd({ title: "Saved title" }) });
  view();
  expect(await screen.findByText(/Saved title/)).toBeTruthy();
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: fail("x") });
  view({ number: 6 });
  await waitFor(() => expect(calls("saved_pull_request_diff")).toContainEqual({ cwd: "/src/widgets", number: 6 }));
  expect(screen.getAllByText("Loading…")).toHaveLength(1);
});

test("keeps the last good view with the error above it when a refresh fails", async () => {
  backend({ pull_request_diff: () => prd({ isDraft: true }), ready_pull_request: () => null });
  view();
  await screen.findByText(/Add things/);
  handlers.pull_request_diff = fail("rate limited");
  fireEvent.click(button("Ready for review"));
  expect(await screen.findByText("Could not refresh this pull request: rate limited")).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("#5 Add things");
});

test("shimmers the title only until the first fetch answers, not on later reloads", async () => {
  let answer: (v: unknown) => void = () => {};
  backend({ pull_request_diff: () => new Promise((r) => (answer = r)), saved_pull_request_diff: () => prd({ title: "Saved title" }), ready_pull_request: () => null });
  view();
  await screen.findByText(/Saved title/);
  expect(screen.getByRole("heading", { level: 2 }).getAttribute("aria-busy")).toBe("true");
  expect(screen.queryByRole("status", { name: "Loading pull request" })).toBeNull();
  answer(prd({ isDraft: true }));
  await screen.findByText(/Add things/);
  expect(screen.getByRole("heading", { level: 2 }).getAttribute("aria-busy")).toBeNull();
  handlers.pull_request_diff = () => new Promise(() => {});
  fireEvent.click(button("Ready for review"));
  await waitFor(() => expect(calls("ready_pull_request")).toHaveLength(1));
  expect(screen.getByRole("heading", { level: 2 }).getAttribute("aria-busy")).toBeNull();
});
