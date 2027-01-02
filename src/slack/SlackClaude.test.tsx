import { act, fireEvent, renderHook, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, calls, chat, stub } from "../chat/chat.helpers";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { AGENT_LINK_EVENT } from "../util";
import { useSlackThreads } from "./useSlackThreads";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;

const MESSAGES = [
  { ts: "1765900000.000100", user: "U1", name: "ann", text: "Invoices went out twice.", mention: false, files: [], forwarded: [] },
  { ts: "1765900060.000200", user: "U2", name: "bob", text: "@me can you check?", mention: true, files: [], forwarded: [] },
  { ts: "1765900120.000300", user: "U1", name: "ann", text: "Here's the list.", mention: false, files: [], forwarded: [] },
];

function show(over: Partial<typeof BILLING_THREAD>) {
  const slack = { threads: SLACK_THREADS, asking: new Set<number>(), finished: new Set<number>(), waiting: new Set<number>(), anyWaiting: false, current: { ...BILLING_THREAD, ...over }, messages: MESSAGES, firstUnreadTs: null, pick: vi.fn(), end: vi.fn(async () => {}), muteSender: vi.fn(async () => {}), bringIn: vi.fn(async () => {}), update: vi.fn(async () => BILLING_THREAD), setProjects: vi.fn(async () => BILLING_THREAD), refresh: vi.fn() };
  chat(stub({ slack }));
  return slack;
}

// The text of each message and of the unseen line, in order.
const lines = () => [...document.querySelectorAll(".slack-messages > li")].map((li) => (li.classList.contains("slack-unseen") ? "---" : li.querySelector(".slack-text")?.textContent));

test("before Claude is in there is no unseen line, and Bring in Claude starts it", () => {
  const slack = show({});
  expect(lines()).toEqual(["Invoices went out twice.", "@me can you check?", "Here's the list."]);
  expect(screen.queryByRole("button", { name: /Update with unseen messages/ })).toBeNull();
  fireEvent.click(button("Bring in Claude"));
  expect(slack.bringIn).toHaveBeenCalledWith(1);
});

test("Claude cannot be brought in before the triager has found a project for it", () => {
  chat(stub({ slack: { threads: SLACK_THREADS, asking: new Set<number>(), finished: new Set<number>(), waiting: new Set<number>(), anyWaiting: false, current: ANN_DM, messages: [], firstUnreadTs: null, pick: vi.fn(), end: vi.fn(async () => {}), muteSender: vi.fn(async () => {}), bringIn: vi.fn(async () => {}), update: vi.fn(async () => BILLING_THREAD), setProjects: vi.fn(async () => BILLING_THREAD), refresh: vi.fn() } }));
  expect(button("Bring in Claude").hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Waiting for its projects…")).toBeTruthy();
});

test("a triaged conversation with no project says Claude has nowhere to work", () => {
  show({ projects: [] });
  expect(button("Bring in Claude").hasAttribute("disabled")).toBe(true);
  expect(document.querySelector(".claude-buttons")?.textContent).toMatch(/No project matches it/);
});

test("with Claude in, the line sits under the last message it has seen and Update gives it the ones below", () => {
  const slack = show({ agent_item: 117, seen_ts: MESSAGES[0].ts });
  expect(lines()).toEqual(["Invoices went out twice.", "---", "@me can you check?", "Here's the list."]);
  expect(document.querySelector(".slack-unseen")?.textContent).toBe("claude unseen from this point");
  fireEvent.click(button("Update with unseen messages (2)"));
  expect(slack.update).toHaveBeenCalledWith(1);
  expect(screen.queryByRole("button", { name: "Bring in Claude" })).toBeNull();
});

test("with one message Claude has not seen, Update counts it", () => {
  show({ agent_item: 117, seen_ts: MESSAGES[1].ts });
  expect(button("Update with unseen messages (1)").hasAttribute("disabled")).toBe(false);
});

test("once Claude has seen every message the line is at the bottom, Update is greyed out, and Open Claude opens its conversation", () => {
  show({ agent_item: 117, seen_ts: MESSAGES[2].ts });
  expect(lines()).toEqual(["Invoices went out twice.", "@me can you check?", "Here's the list.", "---"]);
  expect(button("Update with unseen messages").hasAttribute("disabled")).toBe(true);
  const opened = vi.fn();
  addEventListener(AGENT_LINK_EVENT, opened);
  fireEvent.click(button("Chat Open Claude"));
  removeEventListener(AGENT_LINK_EVENT, opened);
  expect((opened.mock.calls[0][0] as CustomEvent).detail).toEqual({ item: 117, project: "api" });
});

test("bringing Claude in and updating it ask the Mac, then read the conversation again; Claude's conversation opens once in", async () => {
  backend(slackAnswers(true));
  const { result } = renderHook(() => useSlackThreads(true, false, true, []));
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  const opened = vi.fn();
  addEventListener(AGENT_LINK_EVENT, opened);
  await act(() => result.current.bringIn(1));
  removeEventListener(AGENT_LINK_EVENT, opened);
  expect((opened.mock.calls[0][0] as CustomEvent).detail).toEqual({ item: 117, project: "api" });
  await waitFor(() => expect(result.current.current?.agent_item).toBe(117));
  expect(result.current.current?.seen_ts).toBe("1765900180.000400");
  await act(() => result.current.update(1));
  expect(calls("bring_claude_into_slack_thread")).toEqual([{ id: 1 }]);
  expect(calls("update_slack_claude")).toEqual([{ id: 1 }]);
});
