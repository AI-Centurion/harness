// The Jira issue pane: the saved copy, Jira's answer, comments, Triage and Chat.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { JIRA_ISSUES } from "../mock/jira";
import { JiraPane } from "./JiraPane";
import { calls, serveJira, settle } from "./jira.helpers";

const [issue] = JIRA_ISSUES;
const { url } = issue;
beforeEach(() => localStorage.clear());

const pane = (hasTicket = false, onChat = vi.fn(async () => true)) => render(<JiraPane project="harness" url={url} hasTicket={hasTicket} onChat={onChat} />);
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });

test("shows the saved copy at once, then Jira's answer with the comments", async () => {
  let answer: (i: unknown) => void = () => {};
  const { comments: _comments, text: _text, ...saved } = issue;
  serveJira(true, { saved_jira_issue: () => ({ ...saved, title: "Old title" }), jira_issue: () => new Promise((resolve) => (answer = resolve)) });
  pane();
  expect(await screen.findByRole("heading", { name: "WEB-91 Old title" })).toBeTruthy();
  expect(screen.getByText("Loading comments…")).toBeTruthy();
  expect(button("Chat").disabled).toBe(true);
  await act(async () => answer(issue));
  expect(screen.getByRole("heading", { name: `WEB-91 ${issue.title}` })).toBeTruthy();
  expect(screen.getByRole("button", { name: /Bo Chen/ })).toBeTruthy();
  expect([...document.querySelectorAll(".jira-details dd")].map((d) => d.textContent)).toEqual(["In Progress", "Bug", "High", "Sam Lee", "Ann Ortiz", expect.stringContaining("2026"), "checkout, mobile"]);
});

test("a failed refresh keeps the saved copy and says why; with no copy only the error shows", async () => {
  const fail = () => {
    throw "Jira did not answer.";
  };
  serveJira(true, { jira_issue: fail });
  const { unmount } = pane();
  expect(await screen.findByText("Showing the saved copy: Jira did not answer.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: /^WEB-91/ })).toBeTruthy();
  unmount();
  serveJira(true, { jira_issue: fail, saved_jira_issue: () => null });
  pane();
  expect(await screen.findByText("Jira did not answer.")).toBeTruthy();
});

test("a comment is sent and then shows; one Jira refuses stays in the box", async () => {
  serveJira(true);
  const { unmount } = pane();
  const box = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Add a comment" });
  await settle();
  expect(button("Comment").disabled).toBe(true);
  fireEvent.change(box, { target: { value: " On it " } });
  click("Comment");
  expect(await screen.findByRole("button", { name: /Sam Lee/ })).toBeTruthy();
  expect(calls("comment_on_jira_issue")).toEqual([{ url, body: "On it" }]);
  expect(box.value).toBe("");
  unmount();
  serveJira(true, {
    comment_on_jira_issue: () => {
      throw "Jira refused the comment.";
    },
  });
  pane();
  const again = await screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Add a comment" });
  fireEvent.change(again, { target: { value: "Still on it" } });
  click("Comment");
  expect(await screen.findByText("Jira refused the comment.")).toBeTruthy();
  expect(again.value).toBe("Still on it");
});

test("Triage adds a ticket once; a failure shows and leaves the button", async () => {
  let refuse = true;
  serveJira(true, {
    triage_jira_issue: () => {
      if (refuse) throw "The issue has a ticket already.";
    },
  });
  pane();
  await screen.findByRole("button", { name: "Triage" });
  await settle();
  click("Triage");
  expect(await screen.findByText("The issue has a ticket already.")).toBeTruthy();
  refuse = false;
  click("Triage");
  expect(await screen.findByText(/^Added to the queue\./)).toBeTruthy();
  expect(calls("triage_jira_issue").at(-1)).toEqual({ project: "harness", url });
  expect(screen.queryByRole("button", { name: "Triage" })).toBeNull();
});

test("an issue with a ticket has no Triage; Chat sends its text and Open in Jira opens its page", async () => {
  serveJira(true);
  const onChat = vi.fn(async () => true);
  pane(true, onChat);
  await screen.findByRole("heading", { name: /^WEB-91/ });
  await settle();
  expect(screen.queryByRole("button", { name: "Triage" })).toBeNull();
  click("Chat");
  expect(onChat).toHaveBeenCalledWith(issue.text);
  click("Open in Jira");
  await waitFor(() => expect(calls("open_url")).toEqual([{ url }]));
});
