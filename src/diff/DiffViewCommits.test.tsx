import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, prd, on, chat, view, button } from "./DiffView.helpers";

test("a pull request in the commit list opens in place, or on GitHub with Command held", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        commits: [
          { oid: "c1", message: "Merge child", date: "2026-01-01T10:00:00Z", pr: { number: 7, title: "Child", url: "https://github.com/acme/widgets/pull/7" } },
          { oid: "c2", message: "Plain", date: "2026-01-01T11:00:00Z", pr: null },
        ],
      }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /2 commits/ }));
  fireEvent.click(screen.getByText(/#7 Child/), { metaKey: true });
  expect(calls("open_url")).toEqual([{ url: "https://github.com/acme/widgets/pull/7" }]);
  expect(on.onOpenPr).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText(/#7 Child/));
  expect(on.onOpenPr).toHaveBeenCalledWith(7);
});

test("the commit list opens in place under its toggle, last on the page, and stays open on Escape or a click outside", async () => {
  backend({ pull_request_diff: () => prd({ commits: [{ oid: "c1", message: "Plain", date: "2026-01-01T11:00:00Z", pr: null }] }) });
  view();
  const toggle = await screen.findByRole("button", { name: /1 commit ▾/ });
  const meta = document.querySelector(".pr-meta")!;
  expect(meta.lastElementChild!.lastElementChild).toBe(toggle.parentElement);
  fireEvent.click(toggle);
  expect(toggle.textContent).toBe("1 commit ▴");
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  // The list follows the toggle inside the fact itself, not in a layer over the page.
  expect(toggle.nextElementSibling).toBe(meta.querySelector(".pr-commits-list"));
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.pointerDown(document.body);
  expect(screen.getByText("Plain")).toBeTruthy();
  fireEvent.click(toggle);
  expect(screen.queryByText("Plain")).toBeNull();
  expect(toggle.textContent).toBe("1 commit ▾");
});

test("a merge of the base branch reads merged from it, with its date and no pull request", async () => {
  backend({
    pull_request_diff: () =>
      prd({ commits: [{ oid: "c1", message: "Merge branch 'main' into feat-x", date: "2026-01-01T10:00:00Z", fromBase: "main", pr: null }] }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /1 commit/ }));
  const item = document.querySelector(".pr-commits-list li")!;
  expect(item.querySelector(".pr-commit-message")!.textContent).toBe("merged from main");
  expect(item.querySelector("time")!.getAttribute("dateTime")).toBe("2026-01-01T10:00:00Z");
  expect(item.querySelector("a")).toBeNull();
});

test("no commit list for an empty or missing list", async () => {
  backend({ pull_request_diff: () => prd({ commits: [] }) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: /commits?/ })).toBeNull();
});

test.each(["OPEN", "MERGED", "CLOSED"])("a %s pull request has Chat, which opens the chat dialog headed with its number and title", async (state) => {
  backend({ pull_request_diff: () => prd({ state }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Chat" }));
  expect(chat.onOpen).toHaveBeenCalled();
  const dialog = screen.getByRole("dialog");
  expect(dialog.textContent).toContain("#5 Add things");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Why this?" } });
  fireEvent.click(screen.getByRole("button", { name: "Start" }));
  await waitFor(() => expect(chat.onStart).toHaveBeenCalled());
  expect(chat.onStart.mock.calls[0][0]).toMatch(/^About pull request #5 \(Add things, branch feat-x, .*\):\n\nWhy this\?$/);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(document.activeElement).toBe(button("Chat"));
});
