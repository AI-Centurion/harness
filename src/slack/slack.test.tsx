import { act, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as sounds from "../app/sounds";
import { resetChimesForTest } from "../app/useChimes";
import { useSharedChat } from "../chat";
import { backend, button, calls, chat, stub, tab } from "../chat/chat.helpers";
import { makeItem } from "../mock/fixtures";
import { SLACK_THREADS, slackAnswers } from "../mock/slack";
import { CHATS, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "../mock/shared";
import { AGENT_LINK_EVENT } from "../util";
import { SlackRow } from "./SlackRow";
import { SlackView } from "./SlackView";
import { useSlackTabs } from "./SlackTabs";
import { firstUnread } from "./useFirstUnreadAtOpen";
import { useSlackThreads } from "./useSlackThreads";

const [BILLING_THREAD, ANN_DM] = SLACK_THREADS;

const MESSAGES = [
  { ts: "1765900000.000100", user: "U1", name: "ann", text: "Invoices went out twice.", mention: false, files: [], forwarded: [] },
  { ts: "1765900060.000200", user: "U2", name: "bob", text: "@me can you check?", mention: true, files: [{ id: "F1", name: "chart.png", mimetype: "image/png", url: "https://files.slack.com/F1" }], forwarded: [] },
];

// The owner's chats in the mock back end, with sharing on or off.
function owned(sharing: boolean) {
  const s = makeShared(OWNER_ME, PEOPLE, undefined, CHATS);
  s.sharing = sharing;
  return s;
}

const slackState = (over = {}) => ({ threads: SLACK_THREADS, asking: new Set<number>(), finished: new Set<number>(), waiting: new Set<number>(), anyWaiting: false, current: null, messages: [], firstUnreadTs: null, pick: vi.fn(), end: vi.fn(async () => {}), muteSender: vi.fn(async () => {}), bringIn: vi.fn(async () => {}), update: vi.fn(async () => BILLING_THREAD), setProjects: vi.fn(async () => BILLING_THREAD), refresh: vi.fn(), ...over });

const billingTab = () => screen.getByRole("tab", { name: /billing/ });

test("the Slack tabs come before the chats', and picking one shows its messages and images, with a reply box in place of the chat's", async () => {
  backend({ slack_image: () => "data:image/png;base64,iVBORw0KGgo=" });
  const slack = slackState({ current: BILLING_THREAD, messages: MESSAGES });
  chat(stub({ slack }));
  expect(screen.getAllByRole("tab").map((t) => t.textContent).slice(0, 2)).toEqual(["billing", "ann"]);
  expect(billingTab().getAttribute("aria-selected")).toBe("true");
  expect(tab("Queue jump").getAttribute("aria-selected")).toBe("false");
  expect(document.querySelector(".slack-about")?.textContent).toBe("Open in SlackMute bob");
  fireEvent.click(screen.getByRole("link", { name: "Open in Slack" }));
  expect(calls("open_url")).toEqual([{ url: BILLING_THREAD.permalink }]);
  expect(screen.getByText("@me can you check?").closest("li")?.getAttribute("data-mention")).toBe("true");
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
  expect((screen.getByRole("textbox", { name: "Reply" }) as HTMLInputElement).placeholder).toBe("Reply in the thread");
  expect((await screen.findByRole("img", { name: "chart.png" })).getAttribute("src")).toBe("data:image/png;base64,iVBORw0KGgo=");
  expect(calls("slack_image")).toEqual([{ id: 1, file: "F1" }]);
  fireEvent.click(tab("ann"));
  expect(slack.pick).toHaveBeenCalledWith(2);
  fireEvent.click(button("End billing"));
  expect(slack.end).toHaveBeenCalledWith(1);
  fireEvent.click(button("Mute bob"));
  expect(slack.muteSender).toHaveBeenCalledWith(1);
});

test("a message with only an image shows the image and no empty text", async () => {
  backend({ slack_image: () => "data:image/png;base64,iVBORw0KGgo=" });
  const onlyImage = { ...MESSAGES[1], text: "", mention: false };
  chat(stub({ slack: slackState({ current: BILLING_THREAD, messages: [onlyImage] }) }));
  const line = (await screen.findByRole("img", { name: "chart.png" })).closest("li")!;
  expect(line.querySelector(".slack-text")).toBeNull();
  expect(line.querySelector(".chat-name")?.textContent).toBe("bob");
});

test("a message that only forwards another shows a card with its author, day, source and text", () => {
  backend({});
  const forwarded = { author: "Bob Ray", ts: "1765640800.000100", source: "Thread in #launch", text: "All approved\nGo live" };
  const { rerender } = render(<SlackView thread={ANN_DM} messages={[{ ...MESSAGES[0], text: "", forwarded: [forwarded] }]} firstUnreadTs={null} onMute={() => {}} />);
  const card = () => screen.getByRole("blockquote", { name: "Forwarded message from Bob Ray" });
  expect(card().closest("li")!.querySelector(".chat-name")?.textContent).toBe("ann");
  expect(card().querySelector("time")?.textContent).toMatch(/[A-Z][a-z]+.* \d\d:\d\d$/);
  expect(within(card()).getByText("Thread in #launch")).toBeTruthy();
  expect(card().querySelector(".slack-text")?.textContent).toBe("All approved\nGo live");
  expect(document.querySelectorAll(".slack-text")).toHaveLength(1);
  const sameDay = { author: "Bob Ray", ts: MESSAGES[0].ts, source: "", text: "" };
  rerender(<SlackView thread={ANN_DM} messages={[{ ...MESSAGES[0], forwarded: [sameDay] }]} firstUnreadTs={null} onMute={() => {}} />);
  expect(screen.getByText("Invoices went out twice.")).toBeTruthy();
  expect(card().querySelector("time")?.textContent).toMatch(/^\d\d:\d\d$/);
  expect(card().querySelector(".slack-forwarded-source, .slack-text")).toBeNull();
});

test("the messages stay at the newest unless the user scrolled up, and each thread keeps where the user left it", () => {
  // A list 200px high holding 1000px of messages, whose scroll position jsdom does not keep on its own.
  const tops = new WeakMap<Element, number>();
  const proto = HTMLOListElement.prototype;
  Object.defineProperty(proto, "scrollHeight", { configurable: true, get: () => 1000 });
  Object.defineProperty(proto, "clientHeight", { configurable: true, get: () => 200 });
  Object.defineProperty(proto, "scrollTop", { configurable: true, get() { return tops.get(this) ?? 0; }, set(v: number) { tops.set(this, v); } });
  const thread = { ...BILLING_THREAD, id: 901 };
  const other = { ...ANN_DM, id: 902 };
  const list = () => document.querySelector<HTMLOListElement>(".slack-messages")!;
  const userScrollsTo = (top: number) => {
    fireEvent.wheel(list());
    list().scrollTop = top;
    fireEvent.scroll(list());
  };
  const { rerender, unmount } = render(<SlackView thread={thread} messages={[MESSAGES[0]]} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(1000);
  userScrollsTo(300);
  rerender(<SlackView thread={other} messages={[MESSAGES[0]]} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(1000);
  rerender(<SlackView thread={thread} messages={[MESSAGES[0]]} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(300);
  rerender(<SlackView thread={thread} messages={[MESSAGES[0], { ...MESSAGES[1], files: [] }]} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(300);
  unmount();
  render(<SlackView thread={thread} messages={[MESSAGES[0]]} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(300);
  // Back within a few pixels of the end: it follows the newest again, also when an image makes the list taller.
  userScrollsTo(790);
  list().scrollTop = 500;
  fireEvent.load(list().querySelector("li")!);
  expect(list().scrollTop).toBe(1000);
  for (const key of ["scrollHeight", "clientHeight", "scrollTop"]) delete (proto as unknown as Record<string, unknown>)[key];
});

test("Open in Slack goes to the browser whatever the link looks like", () => {
  backend({});
  const thread = { ...BILLING_THREAD, permalink: "https://harness.invalid/queue/7" };
  chat(stub({ slack: slackState({ current: thread, messages: [MESSAGES[0]] }) }));
  fireEvent.click(screen.getByRole("link", { name: "Open in Slack" }));
  expect(calls("open_url")).toEqual([{ url: "https://harness.invalid/queue/7" }]);
});

test("a DM still being triaged shows only the Open in Slack link and Mute ann; with sharing off only the Slack tabs show", () => {
  chat(stub({ slack: slackState({ current: ANN_DM }), chatsOn: false }));
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["billing", "ann", "launch"]);
  expect(document.querySelector(".slack-about")?.textContent).toBe("Open in SlackMute ann");
  expect(screen.queryByText(/Finding its projects/)).toBeNull();
  expect(screen.queryByRole("button", { name: /New chat/ })).toBeNull();
});

const slackRow = (over: Partial<Parameters<typeof SlackRow>[0]> = {}) => <SlackRow threads={SLACK_THREADS} current={ANN_DM} filtered={false} openItem={null} onOpen={vi.fn()} onAgent={vi.fn()} {...over} />;

test("the sidebar's Slack row is only its heading, which opens the tab while the conversation has no Claude; none, no row", () => {
  const open = vi.fn();
  const agent = vi.fn();
  const { rerender } = render(slackRow({ onOpen: open, onAgent: agent }));
  const row = screen.getByRole("navigation", { name: "Slack" });
  expect(within(row).getAllByRole("button")).toHaveLength(1);
  expect(within(row).queryByText("ann")).toBeNull();
  fireEvent.click(within(row).getByRole("button", { name: "Slack view" }));
  expect(open).toHaveBeenCalledWith(ANN_DM.id);
  expect(agent).not.toHaveBeenCalled();
  rerender(slackRow({ threads: [], current: null, onOpen: open }));
  expect(screen.queryByRole("navigation", { name: "Slack" })).toBeNull();
});

test("with Claude in the conversation, the heading opens it, is current while it is open, and says when the sidebar is filtered", () => {
  const withClaude = { ...BILLING_THREAD, agent_item: 117 };
  const open = vi.fn();
  const agent = vi.fn();
  const opened = vi.fn();
  render(slackRow({ threads: [withClaude, ANN_DM], current: withClaude, filtered: true, openItem: 117, onOpen: open, onAgent: agent }));
  const heading = within(screen.getByRole("navigation", { name: "Slack" })).getByRole("button", { name: "Slack filtered by chat context" });
  expect(heading.getAttribute("aria-current")).toBe("true");
  addEventListener(AGENT_LINK_EVENT, opened);
  fireEvent.click(heading);
  removeEventListener(AGENT_LINK_EVENT, opened);
  expect(opened.mock.calls.map(([e]) => (e as CustomEvent).detail)).toEqual([{ item: 117, project: "api" }]);
  expect(agent).toHaveBeenCalledTimes(1);
  expect(open).not.toHaveBeenCalled();
});

test("the picked Slack tab's book shows its projects, and saving the dialog sends the projects ticked, a new one last", async () => {
  const slack = slackState({ current: BILLING_THREAD, messages: MESSAGES });
  chat(stub({ slack }));
  expect(screen.queryByRole("dialog", { name: "Projects in billing" })).toBeNull();
  fireEvent.click(button("Chat context: Billing API"));
  const dialog = screen.getByRole("dialog", { name: "Projects in billing" });
  const boxes = within(dialog).getAllByRole("checkbox") as HTMLInputElement[];
  expect(boxes.filter((b) => b.checked)).toHaveLength(1);
  fireEvent.click(boxes.find((b) => !b.checked)!);
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(slack.setProjects).toHaveBeenCalledTimes(1));
  const [id, picked] = slack.setProjects.mock.calls[0] as unknown as [number, string[]];
  expect(id).toBe(1);
  expect(picked[0]).toBe("api");
  expect(picked).toHaveLength(2);
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Projects in billing" })).toBeNull());
  fireEvent.click(button("Chat context: Billing API"));
  expect(screen.getByRole("dialog", { name: "Projects in billing" })).toBeTruthy();
});

test("the owner's Slack conversations are read, the first picked when asked, and a shown one marked read, its first unread message kept", async () => {
  backend(slackAnswers(true));
  const { result, rerender } = renderHook(({ showing }) => useSlackThreads(true, showing, true, []), { initialProps: { showing: false } });
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  await waitFor(() => expect(result.current.messages).toHaveLength(4));
  expect(calls("read_slack_thread")).toEqual([]);
  expect(result.current.firstUnreadTs).toBeUndefined();
  rerender({ showing: true });
  await waitFor(() => expect(calls("read_slack_thread")).toEqual([{ id: 1 }]));
  await waitFor(() => expect(result.current.current?.unread).toBe(0));
  // The first message after Slack's marker, as it was when the tab showed, until it stops showing.
  await waitFor(() => expect(result.current.firstUnreadTs).toBe("1765900120.000300"));
  expect(result.current.current?.read_ts).toBe("1765900180.000400");
  rerender({ showing: false });
  expect(result.current.firstUnreadTs).toBeUndefined();
  // Shown again, everything was read in Harness, so it starts at the bottom.
  rerender({ showing: true });
  await waitFor(() => expect(result.current.firstUnreadTs).toBeNull());
  await act(() => result.current.end(1));
  await waitFor(() => expect(result.current.threads.map((t) => t.id)).toEqual([2, 3, 4]));
});

test("a Slack tab read to its end in Slack, or with no marker, starts at the bottom", async () => {
  backend(slackAnswers(true));
  const { result } = renderHook(() => useSlackThreads(true, true, true, []));
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  for (const id of [2, 3]) {
    act(() => result.current.pick(id));
    await waitFor(() => expect(result.current.firstUnreadTs).toBeNull());
  }
});

test("the first unread message is the first after the read position that is not the user's own", () => {
  const m = (ts: string, user: string) => ({ ts, user, name: user, text: ts, mention: false, files: [], forwarded: [] });
  const messages = [m("1.0", "U1"), m("2.0", "U0ME"), m("3.0", "U1")];
  expect(firstUnread(messages, "1.0", "U0ME")).toBe("3.0");
  expect(firstUnread(messages, "3.0", "U0ME")).toBeNull();
  expect(firstUnread(messages, null, "U0ME")).toBeNull();
});

test("a reply sent from a Slack tab shows in it on refresh, before the next 3-second read", async () => {
  const answers = slackAnswers(true);
  answers.slack_sign_in();
  backend(answers);
  const { result } = renderHook(() => useSlackThreads(true, false, true, []));
  await waitFor(() => expect(result.current.messages).toHaveLength(4));
  answers.slack_post_reply({ id: 1, text: "on it" });
  act(() => result.current.refresh());
  await waitFor(() => expect(result.current.messages.at(-1)?.text).toBe("on it"), { timeout: 1000 });
});

test("a new mention in a Slack tab knocks, and does not chime", async () => {
  resetChimesForTest();
  vi.stubGlobal("AudioContext", class { resume = async () => {}; });
  const knock = vi.spyOn(sounds, "startKnock").mockReturnValue();
  const chime = vi.spyOn(sounds, "startChime").mockReturnValue();
  let mentions = 1;
  backend({ ...slackAnswers(true), slack_threads: () => [{ ...BILLING_THREAD, mentions }] });
  const { result } = renderHook(() => useSlackThreads(true, false, true, []));
  await waitFor(() => expect(result.current.threads).toHaveLength(1));
  resetChimesForTest();
  await act(async () => {});
  knock.mockClear();
  mentions = 2;
  act(() => result.current.refresh());
  await waitFor(() => expect(knock).toHaveBeenCalledTimes(1));
  expect(chime).not.toHaveBeenCalled();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("a guest's Collaborate never asks for Slack conversations", async () => {
  backend(slackAnswers(true));
  const { result } = renderHook(() => useSlackThreads(false, true, true, []));
  await new Promise((r) => setTimeout(r, 20));
  expect(result.current.threads).toEqual([]);
  expect(calls("slack_threads")).toEqual([]);
});

test("opening a Slack conversation under the queue opens the queue and Collaborate, and narrows the sidebar to it", async () => {
  backend({ ...sharedAnswers(owned(true)), ...slackAnswers(true) });
  const openQueue = vi.fn();
  localStorage.setItem("chatOpen", "0");
  const { result } = renderHook(() => useSharedChat(OWNER_ME, true, openQueue, vi.fn(), []));
  await waitFor(() => expect(result.current.slack.threads).toHaveLength(SLACK_THREADS.length + 1));
  expect(result.current.unreadConversations).toBeGreaterThanOrEqual(2);
  act(() => result.current.openSlack(1));
  expect(openQueue).toHaveBeenCalled();
  expect(result.current.fold.open).toBe(true);
  expect(result.current.focus).toEqual({ title: "billing", projects: ["api"] });
  act(() => result.current.pick(1));
  expect(result.current.slack.current).toBeNull();
});

test("with sharing off, Collaborate still shows for the owner's Slack conversations, the first one picked", async () => {
  backend({ ...sharedAnswers(owned(false)), ...slackAnswers(true) });
  const { result } = renderHook(() => useSharedChat(OWNER_ME, false, vi.fn(), vi.fn(), []));
  await waitFor(() => expect(result.current.on).toBe(true));
  expect(result.current.chatsOn).toBe(false);
  expect(result.current.slack.current?.id).toBe(1);
});

test("a Slack conversation's Claude that asks or is blocked marks its tab as waiting, as the sidebar's red dot does, even once read", async () => {
  backend({ ...slackAnswers(true), slack_threads: () => SLACK_THREADS });
  const asking = [makeItem({ id: 300, agent_asking: true })];
  const { result, rerender } = renderHook(({ workers }) => useSlackThreads(true, true, true, workers), { initialProps: { workers: asking } });
  await waitFor(() => expect([...result.current.waiting]).toEqual([3]));
  expect([...result.current.asking]).toEqual([3]);
  expect(result.current.anyWaiting).toBe(true);
  rerender({ workers: [makeItem({ id: 300, agent_blocked: "Needs a secret" })] });
  expect([...result.current.waiting]).toEqual([3]);
  rerender({ workers: [makeItem({ id: 300 })] });
  expect(result.current.anyWaiting).toBe(false);
});

test("a tab with a Claude and unread messages is waiting until it is read; one without a Claude is not", async () => {
  backend(slackAnswers(true));
  const { result } = renderHook(() => useSlackThreads(true, true, true, []));
  await waitFor(() => expect([...result.current.waiting]).toEqual([4]));
  act(() => result.current.pick(4));
  await waitFor(() => expect(calls("read_slack_thread")).toContainEqual({ id: 4 }));
  await waitFor(() => expect(result.current.anyWaiting).toBe(false));
});

test("a tab's red dot names why: Claude is waiting for you, Claude finished, or the unread count", () => {
  chat(stub({ slack: slackState({ asking: new Set([3]), finished: new Set([1]), waiting: new Set([1, 3]), anyWaiting: true }) }));
  expect(within(screen.getByRole("tab", { name: /^launch/ })).getByRole("img").getAttribute("aria-label")).toBe("Claude is waiting for you");
  expect(within(billingTab()).getByRole("img").getAttribute("aria-label")).toBe("2 unread, Claude finished");
  expect(within(screen.getByRole("tab", { name: /^ann/ })).queryByRole("img")).toBeNull();
  expect(within(billingTab()).getByRole("img").className).toBe("chat-tab-dot claude-needs-you");
});

test("a tab with unread messages and no waiting Claude keeps the orange dot", () => {
  chat(stub({ slack: slackState() }));
  expect(within(billingTab()).getByRole("img").className).toBe("chat-tab-dot");
});

test("a Slack tab's row in the more-chats dropdown picks and ends its conversation", () => {
  const onPick = vi.fn();
  const onEnd = vi.fn();
  const none = new Set<number>();
  const { result } = renderHook(() => useSlackTabs({ threads: SLACK_THREADS, waiting: none, asking: none, finished: none, current: null, projects: [], onPick, onEnd, onProjects: vi.fn(async () => {}) }));
  const launch = result.current.tabs[2];
  launch.onPick();
  launch.end?.onEnd();
  expect(onPick).toHaveBeenCalledWith(3);
  expect(onEnd).toHaveBeenCalledWith(3);
});

test("a Slack tab counts as unread while it has unread messages or a red dot, and its End title says whether it ends a Claude", () => {
  const none = new Set<number>();
  const threads = [...SLACK_THREADS, { ...SLACK_THREADS[1], id: 5, unread: 1 }];
  const { result } = renderHook(() => useSlackTabs({ threads, waiting: new Set([3]), asking: none, finished: none, current: null, projects: [], onPick: vi.fn(), onEnd: vi.fn(), onProjects: vi.fn(async () => {}) }));
  expect(result.current.tabs.map((t) => t.unread)).toEqual([true, false, true, true]);
  expect(result.current.tabs.map((t) => t.end?.title)).toEqual(["End: a new mention opens it again", "End: a new mention opens it again", "End, with its Claude: a new mention opens it again", "End: a new mention opens it again"]);
});

test("a Slack tab whose Claude finished stays waiting until it shows picked", async () => {
  backend({ ...slackAnswers(true), slack_threads: () => SLACK_THREADS });
  const claude = (agent_working: boolean) => [makeItem({ id: 300, agent_working })];
  const { result, rerender } = renderHook(({ workers, showing }) => useSlackThreads(true, showing, true, workers), { initialProps: { workers: claude(true), showing: true } });
  await waitFor(() => expect(result.current.threads).toHaveLength(3));
  rerender({ workers: claude(false), showing: true });
  await waitFor(() => expect([...result.current.finished]).toEqual([3]));
  expect([...result.current.waiting]).toEqual([3]);
  rerender({ workers: claude(false), showing: false });
  act(() => result.current.pick(3));
  expect([...result.current.finished]).toEqual([3]);
  rerender({ workers: claude(false), showing: true });
  await waitFor(() => expect(result.current.anyWaiting).toBe(false));
});
