import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, prd, view, button } from "./DiffView.helpers";

const PIN_LABELS = ["Repository", "Branches", "Files changed", "Opened", "Tokens", "Reviewers", "Agents", "Checks", "Commits"];

test("Info lists every fact with a pin, all pinned by default, and closes on Escape", async () => {
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Info" }));
  const pins = screen.getAllByRole("button", { name: /^Pin / });
  expect(pins.map((p) => p.getAttribute("aria-label"))).toEqual(PIN_LABELS.map((l) => `Pin ${l}`));
  expect(pins.every((p) => p.getAttribute("aria-pressed") === "true")).toBe(true);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("list", { name: "Pull request info" })).toBeNull();
});

test.each([
  ["OPEN", false],
  ["MERGED", true],
])("unpinning a fact on a %s pull request hides it from the page and saves it with closed %s", async (state, closed) => {
  backend({ pull_request_diff: () => prd({ state }), set_pr_pins: ({ id }: { id: string }) => (closed ? { open_unpinned: [], closed_unpinned: [id] } : { open_unpinned: [id], closed_unpinned: [] }) });
  view();
  const meta = () => document.querySelector(".pr-meta")!.textContent;
  await waitFor(() => expect(meta()).toContain("Repository acme/widgets"));
  fireEvent.click(button("Info"));
  fireEvent.click(button("Pin Repository"));
  expect(calls("set_pr_pins")).toEqual([{ closed, id: "repository", pinned: false }]);
  expect(meta()).not.toContain("Repository");
  expect(button("Pin Repository").getAttribute("aria-pressed")).toBe("false");
  // Still listed under Info.
  expect(screen.getByRole("list", { name: "Pull request info" }).textContent).toContain("Repository acme/widgets");
});

test("an open pull request hides only the facts unpinned for open pull requests", async () => {
  backend({ get_pr_pins: () => ({ open_unpinned: ["files"], closed_unpinned: ["repository"] }) });
  view();
  await waitFor(() => expect(document.querySelector(".pr-meta")!.textContent).not.toContain("files changed"));
  expect(document.querySelector(".pr-meta")!.textContent).toContain("Repository acme/widgets");
});

test("a closed pull request hides the facts unpinned for closed pull requests", async () => {
  backend({ pull_request_diff: () => prd({ state: "CLOSED" }), get_pr_pins: () => ({ open_unpinned: ["files"], closed_unpinned: ["repository"] }) });
  view();
  await waitFor(() => expect(document.querySelector(".pr-meta")!.textContent).not.toContain("Repository"));
  expect(document.querySelector(".pr-meta")!.textContent).toContain("files changed");
});
