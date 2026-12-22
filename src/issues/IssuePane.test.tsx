import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { IssuePane } from "./IssuePane";
import { isDropped, type Issue } from "./issues";

let n = 0;
let issue: Issue;
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

function backend(over: Record<string, (a: any) => unknown> = {}) {
  const all: Record<string, (a: any) => unknown> = { issue_detail: () => issue, ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: any) => all[cmd]?.(a)) as typeof invoke);
}

beforeEach(() => {
  n++;
  issue = {
    number: 7,
    title: "Crash on start",
    url: `https://github.com/org/one/issues/7-${n}`,
    body: "It **crashes**.",
    labels: ["triage", "bug"],
    comments: [{ author: "ann", body: "Me too, every time.", url: `https://github.com/org/one/issues/7#issuecomment-5` }],
    text: "GitHub issue #7: Crash on start",
  };
  vi.mocked(invoke).mockClear();
  backend();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

const pane = (onChat = vi.fn(async () => true)) => render(<IssuePane project="p" cwd="/a" number={7} onChat={onChat} />);

test("shows the title, formatted body and labels; a comment opens to its text, and Reply opens it on GitHub", async () => {
  pane();
  expect(await screen.findByRole("heading", { name: "#7 Crash on start" })).toBeTruthy();
  expect(screen.getByText("crashes").tagName).toBe("STRONG");
  expect(within(screen.getByRole("list", { name: "Labels" })).getAllByRole("listitem").map((l) => l.textContent)).toEqual(["triage", "bug"]);
  const toggle = screen.getByRole("button", { name: /ann/ });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(toggle);
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  expect(document.querySelector(".issue-comment-body")!.textContent).toContain("Me too, every time.");
  fireEvent.click(screen.getByRole("button", { name: "Reply" }));
  expect(calls("open_url")).toEqual([{ url: issue.comments[0].url }]);
  fireEvent.click(screen.getByRole("button", { name: "Open on GitHub" }));
  expect(calls("open_url").at(-1)).toEqual({ url: issue.url });
});

test("Chat starts a conversation with the issue's text", async () => {
  const onChat = vi.fn(async () => true);
  pane(onChat);
  fireEvent.click(await screen.findByRole("button", { name: "Chat" }));
  expect(onChat).toHaveBeenCalledWith(issue.text);
});

test("Triage adds the issue to the queue and drops its row; a failure shows and keeps it", async () => {
  backend({
    triage_issue: () => {
      throw "no project";
    },
  });
  pane();
  fireEvent.click(await screen.findByRole("button", { name: "Triage" }));
  expect(await screen.findByText("no project")).toBeTruthy();
  expect(isDropped(issue.url)).toBe(false);
  backend();
  fireEvent.click(screen.getByRole("button", { name: "Triage" }));
  expect(await screen.findByText(/Added to the queue/)).toBeTruthy();
  expect(calls("triage_issue").at(-1)).toEqual({ project: "p", cwd: "/a", number: 7 });
  expect(isDropped(issue.url)).toBe(true);
  expect(screen.queryByRole("button", { name: "Triage" })).toBeNull();
});

test("Won't fix asks why, then closes the issue with that reason", async () => {
  pane();
  fireEvent.click(await screen.findByRole("button", { name: "Won't fix" }));
  const dialog = screen.getByRole("dialog");
  const close = within(dialog).getByRole("button", { name: "Send" }) as HTMLButtonElement;
  expect(close.disabled).toBe(true);
  fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: "Works as intended" } });
  await act(async () => fireEvent.click(close));
  expect(calls("wont_fix_issue")).toEqual([{ cwd: "/a", number: 7, reason: "Works as intended" }]);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText("Closed as not planned.")).toBeTruthy();
  expect(isDropped(issue.url)).toBe(true);
});

test("a failed close stays in the dialog with its error, and a failed load says why", async () => {
  backend({
    wont_fix_issue: () => {
      throw "HTTP 403";
    },
  });
  const r = pane();
  fireEvent.click(await screen.findByRole("button", { name: "Won't fix" }));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "dup" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Send" })));
  expect(within(screen.getByRole("dialog")).getByText("HTTP 403")).toBeTruthy();
  r.unmount();
  backend({
    issue_detail: () => {
      throw "not found";
    },
  });
  pane();
  expect(await screen.findByText("not found")).toBeTruthy();
});

test("the saved copy shows until GitHub answers, and stays with the reason when GitHub fails", async () => {
  let fail: (e: string) => void = () => {};
  backend({ saved_issue: () => ({ ...issue, title: "Saved title" }), issue_detail: () => new Promise((_, reject) => (fail = reject)) });
  pane();
  expect(await screen.findByRole("heading", { name: "#7 Saved title" })).toBeTruthy();
  await act(async () => fail("GitHub did not answer."));
  expect(screen.getByText("Showing the saved copy: GitHub did not answer.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "#7 Saved title" })).toBeTruthy();
});

test("a ticket's issue is read by the ticket's id, with no Triage or Won't fix", async () => {
  backend({ ticket_issue: () => issue });
  render(<IssuePane project="p" ticket={12} onChat={async () => true} />);
  expect(await screen.findByRole("heading", { name: "#7 Crash on start" })).toBeTruthy();
  expect(calls("saved_ticket_issue")).toEqual([{ id: 12 }]);
  expect(calls("ticket_issue")).toEqual([{ id: 12 }]);
  expect(screen.queryByRole("button", { name: "Triage" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Won't fix" })).toBeNull();
});
