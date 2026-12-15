// The shared chat (chat.tsx): its helpers, its polling, the desktop and phone views for the owner and for a guest,
// and every call it makes, with Tauri's back end mocked.
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  CHAT_POLL_MS,
  CONVERSATION_LINK_EVENT,
  ChatButton,
  ChatDrawer,
  NO_CHAT,
  SharedChat,
  ShownPaneContext,
  chatPeople,
  chatShown,
  hhmm,
  openConversation,
  placeholder,
  tone,
  useChat,
  useChatUnread,
  useSharedChat,
  logKey,
  useShowPane,
  useShownPane,
  VOTE_EVENT,
  VotePopup,
  looksLikeQuestion,
  votes,
  withQueueLinks,
  type Chat,
  type ChatLeave,
  type DeliveryLine,
  type OpenVote,
  type ShownPane,
} from "./chat";
import { CHAT, GUEST_ME, OWNER_ME } from "./mock/shared";
import { makeItem, makePr, makePrDiff, makeProject } from "./mock/fixtures";
import { BriefView } from "./queue";
import { ArchivedItemView, MetricsPane } from "./metrics";
import { BranchFileDiff, DiffView } from "./diff";
import { ArtifactView, FileView } from "./files";
import { LogView } from "./log";
import { itemTitle, type ArchivedItem } from "./util";
import { MeContext, type Whoami } from "./sharing";
import { phoneLayout, PR_LINK_EVENT, QUEUE_LINK, usePhone } from "./util";

// jsdom has no ResizeObserver, which the artifact, log and pull request panes watch their size with.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

type Handler = (args: any) => unknown;
function backend(handlers: Record<string, Handler> = {}) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

const INVITES = [
  { login: "daniel@adeptmind.ai", name: "Daniel", added_at: "2026-12-01 09:00:00" },
  { login: "priya@adeptmind.ai", name: "Priya", added_at: "2026-12-01 09:00:00" },
];
const FULL: Chat = { ...CHAT, invites: INVITES };
const SHOWN: ShownPane = { kind: "log", key: "sid-x/tx", name: "Queue jump with Daniel", pane: "%3" };

beforeEach(() => {
  backend();
  localStorage.clear();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => vi.useRealTimers());

function view(ui: ReactNode, me: Whoami = OWNER_ME, shown: ShownPane | null = SHOWN) {
  return render(
    <MeContext.Provider value={me}>
      <ShownPaneContext.Provider value={[shown, () => {}]}>{ui}</ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
}

test("the owner sees the chat unless sharing is switched off; a guest always does", () => {
  expect(chatShown(OWNER_ME, NO_CHAT)).toBe(false);
  expect(chatShown(OWNER_ME, FULL)).toBe(true);
  expect(chatShown(GUEST_ME, NO_CHAT)).toBe(true);
  expect(chatShown(OWNER_ME, { ...NO_CHAT, sharing: true })).toBe(true);
});

test("each author has a tone: the owner's, Claude's, one of four for the people invited, or a plain one", () => {
  const five = [...INVITES, ...["c", "d", "e"].map((l) => ({ login: l, name: l, added_at: "" }))];
  expect(tone("owner", five)).toBe("owner");
  expect(tone("claude", five)).toBe("claude");
  expect(five.map((i) => tone(i.login, five))).toEqual(["guest-0", "guest-1", "guest-2", "guest-3", "guest-0"]);
  expect(tone("gone@x.com", five)).toBe("guest");
});

test("the people are the host, then the people invited, with notes for the reader", () => {
  expect(chatPeople(OWNER_ME, INVITES).map((p) => `${p.name} ${p.note} ${p.tone}`)).toEqual(["Will host owner", "Daniel  guest-0", "Priya  guest-1"]);
  expect(chatPeople(GUEST_ME, INVITES).map((p) => `${p.name} ${p.note}`)).toEqual(["Will host", "Daniel ", "Priya "]);
});

test("the host is named from whoami, else the owner's own name, else Owner", () => {
  expect(chatPeople({ ...GUEST_ME, owner: "" }, [])[0].name).toBe("Owner");
  expect(chatPeople({ ...OWNER_ME, owner: "" }, [])[0].name).toBe("Will");
  expect(chatPeople({ ...OWNER_ME, owner: "", name: "" }, [])[0].name).toBe("Owner");
});

test("the placeholder names everyone else in the chat", () => {
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, INVITES))).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, [...INVITES, { login: "s", name: "Sam", added_at: "" }]))).toBe("Message Daniel, Priya and Sam · @Claude to ask Claude");
  expect(placeholder(GUEST_ME, chatPeople(GUEST_ME, INVITES.slice(0, 1)))).toBe("Message Will · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, []))).toBe("Message the chat · @Claude to ask Claude");
});

test("times show as hours and minutes, and nothing for a bad one", () => {
  expect(hhmm("2026-12-01T09:05:00Z")).toBe(new Date("2026-12-01T09:05:00Z").toTimeString().slice(0, 5));
  expect(hhmm("not a time")).toBe("");
});

test("item numbers become links, except in code and inside other words or links", () => {
  expect(withQueueLinks("see T103 and T7.")).toBe(`see [T103](${QUEUE_LINK}103) and [T7](${QUEUE_LINK}7).`);
  expect(withQueueLinks("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107")).toBe("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107");
});

test("the chat is read at once, every 3 seconds, and again on reload; a failed read keeps the last", async () => {
  vi.useFakeTimers();
  let answer: () => Chat = () => FULL;
  backend({ chat_messages: () => answer() });
  const { result, unmount } = renderHook(() => useChat());
  expect(result.current.chat).toBe(NO_CHAT);
  await act(async () => {});
  expect(result.current.chat).toEqual(FULL);
  answer = () => {
    throw "offline";
  };
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS));
  expect(calls("chat_messages")).toHaveLength(2);
  expect(result.current.chat).toEqual(FULL);
  answer = () => NO_CHAT;
  await act(async () => result.current.reload());
  expect(calls("chat_messages")).toHaveLength(3);
  expect(result.current.chat).toEqual(NO_CHAT);
  unmount();
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS * 2));
  expect(calls("chat_messages")).toHaveLength(3);
});

test("a read that answers after the chat is gone changes nothing", async () => {
  let answer!: (c: Chat) => void;
  backend({ chat_messages: () => new Promise<Chat>((r) => (answer = r)) });
  const { result, unmount } = renderHook(() => useChat());
  unmount();
  await act(async () => answer(FULL));
  expect(result.current.chat).toBe(NO_CHAT);
});

test("a shown pane is told to the chat until it is not shown", () => {
  const set = vi.fn();
  const wrapper = ({ children }: { children: ReactNode }) => <ShownPaneContext.Provider value={[null, set]}>{children}</ShownPaneContext.Provider>;
  const { rerender, unmount } = renderHook(({ log }: { log: ShownPane | null }) => useShowPane(log), { wrapper, initialProps: { log: SHOWN as ShownPane | null } });
  expect(set).toHaveBeenLastCalledWith(SHOWN);
  rerender({ log: { ...SHOWN } });
  expect(set).toHaveBeenCalledTimes(1);
  rerender({ log: null });
  expect(set).toHaveBeenLastCalledWith(null);
  expect(set).toHaveBeenCalledTimes(2);
  unmount();
  expect(set).toHaveBeenCalledTimes(2);
});

test("with no provider there is no shown pane and showing one does nothing", () => {
  expect(renderHook(() => useShownPane()).result.current).toBeNull();
  expect(() => renderHook(() => useShowPane(SHOWN)).unmount()).not.toThrow();
});

// The pane each view tells the chat it shows, with the back end answering nothing.
function shownBy(ui: ReactNode) {
  backend(Object.fromEntries(["queue_brief", "project_metrics", "pull_request_diff", "saved_pull_request_diff", "branch_file_diff", "read_file", "read_markdown", "open_artifact"].map((c) => [c, () => new Promise(() => {})])));
  const set = vi.fn();
  render(
    <MeContext.Provider value={OWNER_ME}>
      <ShownPaneContext.Provider value={[null, set]}>{ui}</ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
  return set.mock.calls[0]?.[0];
}

test("each kind of pane tells the chat what it shows", () => {
  const item = makeItem({ id: 7, description: "Fix the queue jump" });
  const archived: ArchivedItem = { ...item, times: {} as ArchivedItem["times"], spawned: {}, usage: { models: [], input: 0, output: 0, cache_read: 0, cache_write: 0, agent_secs: 0, sessions: 0 }, times_line: "", usage_line: "" } as ArchivedItem;
  const starter = { error: null, onOpen: () => {}, onStart: async () => true };
  const none = () => {};
  const pane = (kind: ShownPane["kind"], key: string, name: string, tmux: string | null = null) => ({ kind, key, name, pane: tmux });
  expect(shownBy(<BriefView item={item} error={null} personas={null} projects={[]} call={async () => true} running={undefined} chat={starter} onDelete={none} onArchive={none} onMoved={none} onPr={none} />)).toEqual(pane("brief", "7", itemTitle(item)));
  expect(shownBy(<ArchivedItemView item={archived} group={1} />)).toEqual(pane("archived", "7", itemTitle(item)));
  expect(shownBy(<MetricsPane project={makeProject("p1", "Widgets")} onClose={none} />)).toEqual(pane("metrics", "p1", "Widgets"));
  expect(shownBy(<DiffView project="p1" name="Widgets" cwd="/r" number={5} workers={[]} production={false} multi={false} chat={starter} onMerged={none} onOpenPr={none} onSent={none} onWorker={none} />)).toEqual(pane("pr", "/r#5", "#5"));
  expect(shownBy(<BranchFileDiff cwd="/r" branch="feat" path="src/a.ts" from="src/b.ts" />)).toEqual(pane("branch-diff", "/r\nfeat\nsrc/b.ts\nsrc/a.ts", "a.ts on feat"));
  expect(shownBy(<BranchFileDiff cwd="/r" branch="feat" path="a.ts" />)).toEqual(pane("branch-diff", "/r\nfeat\n\na.ts", "a.ts on feat"));
  expect(shownBy(<FileView cwd="/r" path="src/a.ts" name="a.ts" project="p1" tree onSent={none} />)).toEqual(pane("file", "tree\np1\nsrc/a.ts", "a.ts"));
  expect(shownBy(<FileView cwd="/r" path="README.md" name="README.md" project="p1" onSent={none} />)).toEqual(pane("file", "md\n/r\nREADME.md", "README.md"));
  expect(shownBy(<ArtifactView url="https://claude.ai/a/1" name="Plan" />)).toEqual(pane("artifact", "https://claude.ai/a/1", "Plan"));
  expect(shownBy(<LogView sessionId="s1" transcript="t1" agent={{ name: "Fix it", working: false, pane: "%7" }} />)).toEqual(pane("log", "s1/t1", "Fix it", "%7"));
  expect(shownBy(<LogView sessionId="m1" transcript="m1" agent={{ name: "Meta", working: false, pane: "%9" }} assistant={{ intro: "", notice: null, bar: null }} />)).toEqual(pane("assistant", "m1", "Meta", "%9"));
  expect(shownBy(<LogView sessionId="" transcript="" agent={{ name: "Meta", working: false, pane: null }} assistant={{ intro: "", notice: null, bar: null }} />)).toBeUndefined();
});

test("a pull request's pane is named by its title once it has loaded", async () => {
  backend({ pull_request_diff: () => makePrDiff(makePr(5, { title: "Fix it" })), saved_pull_request_diff: () => null, pending_merge: () => null });
  const set = vi.fn();
  render(
    <MeContext.Provider value={OWNER_ME}>
      <ShownPaneContext.Provider value={[null, set]}>
        <DiffView project="p1" name="Widgets" cwd="/r" number={5} workers={[]} production={false} multi={false} chat={{ error: null, onOpen: () => {}, onStart: async () => true }} onMerged={() => {}} onOpenPr={() => {}} onSent={() => {}} onWorker={() => {}} />
      </ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
  await waitFor(() => expect(set).toHaveBeenLastCalledWith({ kind: "pr", key: "/r#5", name: "Fix it (#5)", pane: null }));
});

test("a log's key is its session, with its transcript when that differs", () => {
  expect(logKey("s1", "s1")).toBe("s1");
  expect(logKey("s1", "t1")).toBe("s1/t1");
});

test("opening a conversation sends its session to the app", () => {
  const heard = vi.fn();
  addEventListener(CONVERSATION_LINK_EVENT, (e) => heard((e as CustomEvent).detail), { once: true });
  openConversation("sid-1");
  expect(heard).toHaveBeenCalledWith("sid-1");
});

test("unread counts others' messages since the chat was last open, and opening it marks them seen", () => {
  const { result, rerender } = renderHook(({ chat, open }: { chat: Chat; open: boolean }) => useChatUnread(chat, GUEST_ME, open), { initialProps: { chat: FULL, open: false } });
  expect(result.current).toBe(6);
  rerender({ chat: FULL, open: true });
  expect(result.current).toBe(0);
  expect(localStorage.getItem("chatSeen")).toBe("8");
  rerender({ chat: { ...FULL, messages: [...FULL.messages, { ...FULL.messages[4], id: 9 }] }, open: false });
  expect(result.current).toBe(1);
  expect(renderHook(() => useChatUnread(NO_CHAT, GUEST_ME, true)).result.current).toBe(0);
  expect(localStorage.getItem("chatSeen")).toBe("8");
});

test("the chat button shows the unread count, and none at zero", () => {
  const onOpen = vi.fn();
  const { rerender } = render(<ChatButton unread={2} open={false} onOpen={onOpen} />);
  fireEvent.click(button("Collaborate, 2 unread"));
  expect(onOpen).toHaveBeenCalled();
  expect(document.querySelector(".chat-unread")!.textContent).toBe("2");
  rerender(<ChatButton unread={0} open onOpen={onOpen} />);
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("true");
  expect(document.querySelector(".chat-unread")).toBeNull();
});

test("the owner's chat has the chips, Invite, the delivery, Claude's holding and every message", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  const chips = [...document.querySelectorAll(".chat-chip")].map((c) => c.textContent);
  expect(chips).toEqual(["Daniel", "Priya", "Claude"]);
  expect(button("Invite")).toBeTruthy();
  expect(button("Deliver pane contents to Claude").disabled).toBe(false);
  expect(screen.getByText("Claude has:")).toBeTruthy();
  expect(document.querySelector(".chat-holding")!.textContent).toBe(`dark-mode-toggle to ${hhmm(CHAT.holdings[0].last_time)}×`);
  expect(document.querySelector(".chat-delivery")!.textContent).toBe(`Will delivered the conversation dark-mode-toggle to Claude · ${hhmm(CHAT.messages[0].at)}`);
  expect(screen.getByRole("link", { name: "T103" }).getAttribute("href")).toBe(`${QUEUE_LINK}103`);
  expect(button("Send to Claude in Queue jump with Daniel")).toBeTruthy();
  expect((screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement).placeholder).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(document.querySelector(".resize-handle.bottom")).toBeTruthy();
});

test("a collapsed chat shows only its Collaborate heading, with no chips and no Invite", () => {
  localStorage.setItem("queueChat:p", "0");
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(document.querySelectorAll(".chat-chip")).toHaveLength(0);
  expect(screen.queryByRole("button", { name: "Invite" })).toBeNull();
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("false");
  expect(document.getElementById("chat")!.getAttribute("data-open")).toBe("false");
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(document.querySelector(".resize-handle.bottom")).toBeNull();
});

test("a guest's chat names the host, has no Invite, and says the owner can send Claude's answer", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />, GUEST_ME);
  expect([...document.querySelectorAll(".chat-chip")].map((c) => c.textContent)).toEqual(["Will host", "Priya", "Claude"]);
  expect(screen.queryByRole("button", { name: "Invite" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  expect(screen.getByText("Will can send this to Claude")).toBeTruthy();
});

test("with nothing shown, Deliver is off and Claude's answer has nothing to be sent to", () => {
  view(<SharedChat chat={{ ...FULL, holdings: [] }} reload={() => {}} />, OWNER_ME, null);
  expect(button("Deliver pane contents to Claude").disabled).toBe(true);
  expect(screen.queryByText("Claude has:")).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});

test("a conversation with no pane cannot be sent to", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />, OWNER_ME, { ...SHOWN, pane: null });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});

test("Deliver, withdraw and Send to Claude call the back end and reload", async () => {
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  fireEvent.click(button("Deliver pane contents to Claude"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
  expect(calls("deliver_to_claude")).toEqual([{ kind: "log", key: "sid-x/tx", name: "Queue jump with Daniel" }]);
  fireEvent.click(button("Withdraw dark-mode-toggle from Claude"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(2));
  expect(calls("withdraw_delivery")).toEqual([{ kind: "log", key: "sid-dark-mode-toggle" }]);
  fireEvent.click(button("Send to Claude in Queue jump with Daniel"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(3));
  expect(calls("send_chat_to_claude")).toEqual([{ id: 3, pane: "%3" }]);
});

test("a message is posted and the box emptied; one that fails stays, with the error, until the next works", async () => {
  const reload = vi.fn();
  let fails = true;
  backend({
    post_chat: () => {
      if (fails) throw "The chat is closed.";
    },
  });
  view(<SharedChat chat={FULL} reload={reload} />);
  const input = screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(input, { target: { value: "hi" } });
  fireEvent.click(button("Send"));
  await screen.findByRole("alert");
  expect(screen.getByRole("alert").textContent).toBe("The chat is closed.");
  expect(input.value).toBe("hi");
  expect(reload).not.toHaveBeenCalled();
  fails = false;
  fireEvent.click(button("Send"));
  await waitFor(() => expect(input.value).toBe(""));
  expect(calls("post_chat")).toEqual([{ text: "hi" }, { text: "hi" }]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(reload).toHaveBeenCalledTimes(1);
});

test("Invite opens the Invite dialog, and closing it reloads the chat", async () => {
  backend({ tailnet_people: () => [] });
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  fireEvent.click(button("Invite"));
  const dialog = document.querySelector("dialog.invite") as HTMLDialogElement;
  expect(dialog).toBeTruthy();
  act(() => dialog.close());
  expect(reload).toHaveBeenCalled();
  expect(document.querySelector("dialog.invite")).toBeNull();
});

test("withdrawn lines, and lines whose conversation is gone, read as such", () => {
  const withdrawn = { ...CHAT.messages[0], id: 9, kind: "withdrawn" as const };
  const gone = { ...CHAT.messages[0], id: 10, delivery: null };
  view(<SharedChat chat={{ ...FULL, messages: [withdrawn, gone] }} reload={() => {}} />);
  const lines = [...document.querySelectorAll(".chat-delivery")].map((l) => l.textContent);
  expect(lines[0]).toMatch(/^Will withdrew the conversation dark-mode-toggle from Claude · /);
  expect(lines[1]).toMatch(/^Will delivered a pane to Claude · /);
});

const delivered = (d: Partial<DeliveryLine>) => ({ ...CHAT.messages[0], delivery: { ...CHAT.messages[0].delivery!, ...d } });

test("a delivery line names the kind of pane, and a snapshot Claude holds is as it was at a time", () => {
  const kinds: [DeliveryLine["kind"], string][] = [
    ["assistant", "the conversation"],
    ["brief", "the item"],
    ["archived", "the archived item"],
    ["pr", "the pull request"],
    ["branch-diff", "the branch's changes to"],
    ["file", "the file"],
    ["artifact", "the artifact"],
    ["metrics", "the metrics of"],
  ];
  const messages = kinds.map(([kind], i) => ({ ...delivered({ kind, name: "X" }), id: 20 + i }));
  view(<SharedChat chat={{ ...FULL, messages, holdings: [{ kind: "brief", key: "103", name: "Fix it", last_time: CHAT.holdings[0].last_time }] }} reload={() => {}} />);
  const lines = [...document.querySelectorAll(".chat-delivery")].map((l) => l.textContent);
  kinds.forEach(([, words], i) => expect(lines[i]).toMatch(new RegExp(`^Will delivered ${words} X to Claude · `)));
  expect(document.querySelector(".chat-holding")!.textContent).toBe(`Fix it at ${hhmm(CHAT.holdings[0].last_time)}×`);
});

test("a delivery of an item or pull request links to it, and one with no link only names it", () => {
  const onLeave = vi.fn<(to: ChatLeave) => void>();
  const pr = vi.fn();
  addEventListener(PR_LINK_EVENT, pr);
  const messages = [
    { ...delivered({ kind: "brief", key: "103", name: "Fix it", link: `${QUEUE_LINK}103` }), id: 20 },
    { ...delivered({ kind: "pr", key: "/r#7", name: "Fix it (#7)", link: "https://github.com/o/r/pull/7" }), id: 21 },
    { ...delivered({ kind: "file", key: "md\n/r\nREADME.md", name: "README.md", link: null }), id: 22 },
    { ...delivered({ kind: "log", key: "sid-a/tx", name: "Side chat", link: null }), id: 23 },
  ];
  view(<SharedChat chat={{ ...FULL, messages }} reload={() => {}} onLeave={onLeave} />);
  const item = screen.getByRole("link", { name: "Fix it" });
  item.addEventListener("click", (e) => e.preventDefault());
  fireEvent.click(item);
  expect(onLeave).toHaveBeenLastCalledWith("queue");
  fireEvent.click(screen.getByRole("link", { name: "Fix it (#7)" }));
  expect(onLeave).toHaveBeenLastCalledWith("pane");
  expect(pr).toHaveBeenCalledTimes(1);
  removeEventListener(PR_LINK_EVENT, pr);
  expect(screen.queryByRole("link", { name: "README.md" })).toBeNull();
  expect(screen.getByText(/README\.md/)).toBeTruthy();
  const heard = vi.fn();
  addEventListener(CONVERSATION_LINK_EVENT, (e) => heard((e as CustomEvent).detail), { once: true });
  fireEvent.click(screen.getByRole("link", { name: "Side chat" }));
  expect(heard).toHaveBeenCalledWith("sid-a");
});

test("following a conversation or an item out of the chat says where it went; other clicks do not", () => {
  const onLeave = vi.fn<(to: ChatLeave) => void>();
  const heard = vi.fn();
  addEventListener(CONVERSATION_LINK_EVENT, heard);
  view(<SharedChat chat={FULL} reload={() => {}} onLeave={onLeave} />);
  fireEvent.click(screen.getByRole("link", { name: "dark-mode-toggle" }));
  expect(onLeave).toHaveBeenLastCalledWith("pane");
  expect(heard.mock.calls.map(([e]) => (e as CustomEvent).detail)).toEqual(["sid-dark-mode-toggle"]);
  removeEventListener(CONVERSATION_LINK_EVENT, heard);
  const queueLink = screen.getByRole("link", { name: "T103" });
  queueLink.addEventListener("click", (e) => e.preventDefault());
  fireEvent.click(queueLink);
  expect(onLeave).toHaveBeenLastCalledWith("queue");
  fireEvent.click(screen.getByText("Good, I'll ask for that test."));
  expect(onLeave).toHaveBeenCalledTimes(2);
});

test("links work with no one listening for a leave", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  expect(() => fireEvent.click(screen.getByRole("link", { name: "dark-mode-toggle" }))).not.toThrow();
});

function asPhone(run: () => void) {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    run();
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
}

test("the phone chat has its own Deliver label and no Invite", () =>
  asPhone(() => {
    view(<SharedChat chat={FULL} reload={() => {}} />);
    expect(button("Deliver this to Claude")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Invite" })).toBeNull();
  }));

test("the drawer has no resize handle and ignores a kept height; on a desktop it keeps Invite", () => {
  localStorage.setItem("chatHeight:p", "300");
  view(<SharedChat chat={FULL} reload={() => {}} drawer />);
  expect(screen.queryByRole("separator")).toBeNull();
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(button("Invite")).toBeTruthy();
});

test("the owner's chat with nobody invited and no messages says how to invite", () => {
  view(<SharedChat chat={{ ...NO_CHAT, sharing: true }} reload={() => {}} />);
  expect(screen.getByText("Nobody is invited yet. Invite people on your Tailscale network to read Harness and chat here.")).toBeTruthy();
});

test("on the phone, the empty chat says to invite from the Mac", () =>
  asPhone(() => {
    view(<SharedChat chat={{ ...NO_CHAT, sharing: true }} reload={() => {}} />);
    expect(screen.getByText("Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac.")).toBeTruthy();
  }));

test("the empty-chat hint is gone once someone is invited, once there are messages, and for a guest", () => {
  const hint = () => document.querySelector(".chat-empty");
  const a = view(<SharedChat chat={{ ...NO_CHAT, invites: INVITES }} reload={() => {}} />);
  expect(hint()).toBeNull();
  a.unmount();
  const b = view(<SharedChat chat={CHAT} reload={() => {}} />);
  expect(hint()).toBeNull();
  b.unmount();
  view(<SharedChat chat={NO_CHAT} reload={() => {}} />, GUEST_ME);
  expect(hint()).toBeNull();
});

test("the chat's height follows its handle and is kept", () => {
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const chat = document.getElementById("chat")!;
  expect(chat.style.height).toBe("");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Collaborate height" }), { key: "ArrowUp" });
  expect(chat.style.height).toBe("120px");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Collaborate height" }), { key: "ArrowUp" });
  expect(chat.style.height).toBe("130px");
  expect(localStorage.getItem("chatHeight:p")).toBe("120");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Collaborate height" }), { key: "ArrowDown" });
  expect(localStorage.getItem("chatHeight:p")).toBe("130");
});

test("a kept height is used, and a height not yet set is not saved", () => {
  localStorage.setItem("chatHeight:p", "250");
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(document.getElementById("chat")!.style.height).toBe("250px");
});

test("the heading folds the chat's body, and the open state is kept for the project and survives a remount", () => {
  const first = view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const chat = document.getElementById("chat")!;
  const heading = button("Collaborate");
  expect(heading.getAttribute("aria-expanded")).toBe("true");
  expect(chat.dataset.open).toBe("true");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(false);
  fireEvent.click(heading);
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  expect(chat.dataset.open).toBe("false");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(true);
  expect(screen.queryByRole("separator")).toBeNull();
  expect(localStorage.getItem("queueChat:p")).toBe("0");
  first.unmount();
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(button("Collaborate"));
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("true");
  expect(localStorage.getItem("queueChat:p")).toBe("1");
});

test("a closed chat keeps no height, and another project's chat is open", () => {
  localStorage.setItem("queueChat:p", "0");
  localStorage.setItem("chatHeight:p", "250");
  const first = view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(document.getElementById("chat")!.style.height).toBe("");
  first.unmount();
  view(<SharedChat project="q" chat={FULL} reload={() => {}} />);
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("true");
});

test("dragging the top edge sets the chat's height, and ending the drag keeps it", () => {
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const handle = screen.getByRole("separator", { name: "Collaborate height" });
  Object.assign(handle, { setPointerCapture: vi.fn(), hasPointerCapture: () => true });
  fireEvent.pointerDown(handle, { pointerId: 1 });
  fireEvent.pointerMove(handle, { pointerId: 1, clientY: innerHeight - 300 });
  expect(document.getElementById("chat")!.style.height).toBe("300px");
  fireEvent.lostPointerCapture(handle, { pointerId: 1 });
  expect(localStorage.getItem("chatHeight:p")).toBe("300");
});

test("the drawer's heading is plain text and its body is always open", () => {
  localStorage.setItem("queueChat:", "0");
  view(<SharedChat chat={FULL} reload={() => {}} drawer />);
  expect(screen.getByRole("heading", { name: "Collaborate" }).querySelector("button")).toBeNull();
  expect(document.getElementById("chat-body")!.getAttribute("data-open")).toBe("true");
});

test("usePhone follows the phone layout", () => {
  const add = vi.spyOn(phoneLayout, "addEventListener");
  const remove = vi.spyOn(phoneLayout, "removeEventListener");
  const { result, unmount } = renderHook(() => usePhone());
  expect(result.current).toBe(false);
  expect(add).toHaveBeenCalledWith("change", expect.any(Function));
  unmount();
  expect(remove).toHaveBeenCalledWith("change", add.mock.calls[0][1]);
});

function sharedHook(embedded: boolean, me: Whoami = GUEST_ME) {
  const openQueue = vi.fn();
  const closeQueue = vi.fn();
  backend({ chat_messages: () => FULL });
  const hook = renderHook(() => useSharedChat(me, embedded, openQueue, closeQueue));
  return { ...hook, openQueue, closeQueue };
}

test("in a drawer, leaving for an item opens the queue and leaves Back to chat, which reopens the chat", async () => {
  const { result, openQueue, closeQueue } = sharedHook(false);
  await waitFor(() => expect(result.current.unread).toBe(6));
  expect(result.current.on).toBe(true);
  act(() => result.current.setOpen(true));
  expect(result.current.unread).toBe(0);
  act(() => result.current.leave("queue"));
  expect(result.current.open).toBe(false);
  expect(result.current.back).toBe(true);
  expect(openQueue).toHaveBeenCalled();
  act(() => result.current.reopen());
  expect(closeQueue).toHaveBeenCalled();
  expect(result.current.open).toBe(true);
  expect(result.current.back).toBe(false);
});

test("leaving for a pane does not open the queue, and a chat under the queue has nothing unread", async () => {
  const { result, openQueue } = sharedHook(true, OWNER_ME);
  await waitFor(() => expect(result.current.chat).toEqual(FULL));
  expect(result.current.unread).toBe(0);
  act(() => result.current.leave("pane"));
  expect(openQueue).not.toHaveBeenCalled();
  expect(result.current.back).toBe(true);
});

function drawer(over: Partial<ReturnType<typeof useSharedChat>>) {
  const shared = { chat: FULL, reload: vi.fn(), on: true, open: false, setOpen: vi.fn(), back: false, unread: 0, leave: vi.fn(), reopen: vi.fn(), ...over };
  view(<ChatDrawer shared={shared} />, GUEST_ME);
  return shared;
}

test("the open drawer has a backdrop that closes it", () => {
  const shared = drawer({ open: true });
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  fireEvent.click(document.querySelector(".chat-backdrop")!);
  expect(shared.setOpen).toHaveBeenCalledWith(false);
});

test("after a link out of the drawer, Back to chat reopens it", () => {
  const shared = drawer({ back: true });
  expect(document.getElementById("chat")).toBeNull();
  fireEvent.click(button("‹ Back to chat"));
  expect(shared.reopen).toHaveBeenCalled();
});

test("a closed drawer with no link followed shows nothing", () => {
  const { container } = render(<ChatDrawer shared={{ chat: FULL, reload: vi.fn(), on: true, open: false, setOpen: vi.fn(), back: false, unread: 0, leave: vi.fn(), reopen: vi.fn() }} />);
  expect(container.innerHTML).toBe("");
});

const endDialog = () => document.querySelector("dialog[aria-labelledby='end-chat-title']") as HTMLDialogElement | null;

test("only the owner's open chat has End chat", () => {
  const { unmount } = view(<SharedChat chat={FULL} reload={() => {}} />);
  expect(button("End chat")).toBeTruthy();
  unmount();
  view(<SharedChat chat={FULL} reload={() => {}} />, GUEST_ME);
  expect(screen.queryByRole("button", { name: "End chat" })).toBeNull();
});

test("a collapsed chat has no End chat", () => {
  localStorage.setItem("queueChat:p", "0");
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(screen.queryByRole("button", { name: "End chat" })).toBeNull();
});

test("End chat asks first, naming all it deletes, and Cancel ends nothing", () => {
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  const end = button("End chat");
  fireEvent.click(end);
  const dialog = endDialog()!;
  expect(dialog.open).toBe(true);
  const effects = [...dialog.querySelectorAll("li")].map((l) => l.textContent);
  expect(effects).toEqual([
    "deletes every message in the chat",
    "withdraws everything delivered to Claude",
    "stops the chat's Claude, so the next @Claude starts a new one that knows nothing of this chat",
    "removes every invite, so the people you invited can no longer read Harness until you invite them again",
  ]);
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(endDialog()).toBeNull();
  expect(calls("end_chat")).toEqual([]);
  expect(reload).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(end);
});

test("confirming ends the chat, reloads it and closes the dialog; Escape cannot close it while it ends", async () => {
  let finish = () => {};
  backend({ end_chat: () => new Promise<void>((r) => (finish = r)) });
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  fireEvent.click(button("End chat"));
  const dialog = endDialog()!;
  const cancel = new Event("cancel", { cancelable: true });
  dialog.dispatchEvent(cancel);
  expect(cancel.defaultPrevented).toBe(false);
  fireEvent.click(within(dialog).getByRole("button", { name: "End chat" }));
  expect(within(dialog).getByRole("button", { name: "Ending…" })).toBeTruthy();
  expect((within(dialog).getByRole("button", { name: "Cancel" }) as HTMLButtonElement).disabled).toBe(true);
  const during = new Event("cancel", { cancelable: true });
  dialog.dispatchEvent(during);
  expect(during.defaultPrevented).toBe(true);
  await act(async () => finish());
  expect(calls("end_chat")).toEqual([undefined]);
  expect(reload).toHaveBeenCalledTimes(1);
  expect(endDialog()).toBeNull();
});

test("when ending fails, the dialog stays open and the chat shows why", async () => {
  backend({
    end_chat: () => {
      throw "database is locked";
    },
  });
  view(<SharedChat chat={FULL} reload={() => {}} />);
  fireEvent.click(button("End chat"));
  const dialog = endDialog()!;
  await act(async () => fireEvent.click(within(dialog).getByRole("button", { name: "End chat" })));
  expect(endDialog()!.open).toBe(true);
  expect((within(dialog).getByRole("button", { name: "End chat" }) as HTMLButtonElement).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toBe("database is locked");
});

// Votes: the icon on question lines, the dialog that starts a vote, the popup that asks for one, and the result line.
const [, , , , , DANIEL_ASKS, RESULT, PRIYA_ASKS] = CHAT.messages;
const OPEN = CHAT.votes[0];
const startIcon = () => screen.queryAllByRole("button", { name: "Put this question to a vote" });
const iconLines = () => startIcon().map((b) => b.closest("li")!.querySelector(".chat-text")!.textContent);
const ASKS_CLAUDE = "@Claude why keepOrderUntilGone and not a stable key on the rows?";
const startOn = (text: string) => fireEvent.click(within(lineOf(text)).getByRole("button", { name: "Put this question to a vote" }));
const lineOf = (text: string) => screen.getByText(text, { selector: ".chat-text *" }).closest("li")!;
const voteDialog = () => document.querySelector("dialog[aria-labelledby='vote-title']") as HTMLDialogElement | null;
const startDialog = () => document.querySelector("dialog[aria-labelledby='vote-start-title']") as HTMLDialogElement | null;
const asked: OpenVote = { ...OPEN, voted: ["owner"] };
const chatWith = (...open: OpenVote[]): Chat => ({ ...FULL, votes: open });

test("a line looks like a question when its text, less code, ends with a question mark", () => {
  expect(looksLikeQuestion("Ship it today?")).toBe(true);
  expect(looksLikeQuestion("  Ship it today?  \n")).toBe(true);
  expect(looksLikeQuestion("Ship it today.")).toBe(false);
  expect(looksLikeQuestion("Is it `a?`")).toBe(false);
  expect(looksLikeQuestion("Which one?\n```\nx?\n```")).toBe(true);
  expect(looksLikeQuestion("Look:\n```\nwhy?\n```")).toBe(false);
  expect(looksLikeQuestion("")).toBe(false);
});

test("votes are counted as 1 vote, or N votes", () => {
  expect([0, 1, 2].map(votes)).toEqual(["0 votes", "1 vote", "2 votes"]);
});

test("only question lines with no open vote have the vote icon, with a tooltip saying what it does", () => {
  view(<SharedChat chat={{ ...FULL, votes: [] }} reload={() => {}} />);
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text, PRIYA_ASKS.text]);
  expect(startIcon()[0].title).toBe("Click to put this question to a vote");
});

test("a line with an open vote says until when instead of the icon; a Vote button only shows to who has not voted", () => {
  const { unmount } = view(<SharedChat chat={FULL} reload={() => {}} />);
  const open = lineOf(PRIYA_ASKS.text).querySelector(".chat-vote-open")!;
  expect(open.textContent).toBe(`Voting until ${hhmm(OPEN.ends_at)}`);
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text]);
  unmount();
  view(<SharedChat chat={chatWith(asked)} reload={() => {}} />, GUEST_ME);
  expect(within(lineOf(PRIYA_ASKS.text)).getByRole("button", { name: "Vote" })).toBeTruthy();
});

test("the vote icon opens a dialog with the question, two empty choices and five minutes; Cancel starts nothing", () => {
  view(<SharedChat chat={{ ...FULL, votes: [] }} reload={() => {}} />);
  startOn(DANIEL_ASKS.text);
  const dialog = startDialog()!;
  expect(dialog.open).toBe(true);
  expect(dialog.querySelector(".vote-question")!.textContent).toBe(DANIEL_ASKS.text);
  expect(within(dialog).getAllByRole("textbox").map((i) => (i as HTMLInputElement).value)).toEqual(["", ""]);
  expect((within(dialog).getByRole("spinbutton") as HTMLInputElement).value).toBe("5");
  expect(button("Start vote").disabled).toBe(true);
  fireEvent.click(button("Cancel"));
  expect(startDialog()).toBeNull();
  expect(calls("start_vote")).toEqual([]);
});

test("choices can be added up to ten and removed down to two", () => {
  view(<SharedChat chat={{ ...FULL, votes: [] }} reload={() => {}} />);
  fireEvent.click(startIcon()[0]);
  expect(button("Remove choice 1").disabled).toBe(true);
  for (let i = 2; i < 10; i++) fireEvent.click(button("Add a choice"));
  expect(screen.getAllByRole("textbox", { name: /^Choice/ })).toHaveLength(10);
  expect(button("Add a choice").disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 2" }), { target: { value: "second" } });
  fireEvent.click(button("Remove choice 1"));
  expect(screen.getAllByRole("textbox", { name: /^Choice/ })).toHaveLength(9);
  expect((screen.getByRole("textbox", { name: "Choice 1" }) as HTMLInputElement).value).toBe("second");
  expect(button("Add a choice").disabled).toBe(false);
});

async function fillVote(reload = vi.fn()) {
  view(<SharedChat chat={{ ...FULL, votes: [] }} reload={reload} />);
  startOn(DANIEL_ASKS.text);
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 1" }), { target: { value: "Yes" } });
  fireEvent.change(screen.getByRole("textbox", { name: "Choice 2" }), { target: { value: "No" } });
  fireEvent.change(screen.getByRole("spinbutton"), { target: { value: "0" } });
  expect(button("Start vote").disabled).toBe(true);
  fireEvent.change(screen.getByRole("spinbutton"), { target: { value: "10" } });
  return reload;
}

test("Start vote sends the line, the choices and the minutes, reloads the chat and closes", async () => {
  backend({ start_vote: () => null });
  const reload = await fillVote();
  fireEvent.click(button("Start vote"));
  await waitFor(() => expect(startDialog()).toBeNull());
  expect(calls("start_vote")).toEqual([{ messageId: DANIEL_ASKS.id, choices: ["Yes", "No"], minutes: 10 }]);
  expect(reload).toHaveBeenCalled();
});

test("a vote that cannot start keeps the dialog open with the reason", async () => {
  let fail!: (e: string) => void;
  backend({ start_vote: () => new Promise((_, reject) => (fail = reject)) });
  const reload = await fillVote();
  fireEvent.click(button("Start vote"));
  expect(button("Starting…").disabled).toBe(true);
  await act(async () => fail("Two choices are the same."));
  expect(within(startDialog()!).getByRole("alert").textContent).toBe("Two choices are the same.");
  expect(button("Start vote").disabled).toBe(false);
  expect(reload).not.toHaveBeenCalled();
});

test("the popup asks whoever has not voted, naming who asks, the choices and when it ends", () => {
  const { unmount } = view(<VotePopup chat={chatWith(OPEN)} reload={() => {}} />, GUEST_ME);
  expect(voteDialog()).toBeNull();
  unmount();
  view(<VotePopup chat={chatWith(asked)} reload={() => {}} />, GUEST_ME);
  const dialog = voteDialog()!;
  expect(dialog.open).toBe(true);
  expect(within(dialog).getByRole("heading").textContent).toBe("Will asks you to vote");
  expect(dialog.querySelector(".vote-question")!.textContent).toBe(OPEN.question);
  expect([...dialog.querySelectorAll(".vote-buttons button")].map((b) => b.textContent)).toEqual(OPEN.choices);
  expect(dialog.textContent).toContain(`The vote ends at ${hhmm(OPEN.ends_at)}, or once everyone has voted.`);
});

test("a choice casts the vote, reloads the chat and closes the popup", async () => {
  backend({ cast_vote: () => null });
  const reload = vi.fn();
  view(<VotePopup chat={chatWith(asked)} reload={reload} />, GUEST_ME);
  fireEvent.click(button("Slide"));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(calls("cast_vote")).toEqual([{ voteId: OPEN.id, choice: "Slide" }]);
  expect(voteDialog()).toBeNull();
});

test("a vote that fails keeps the popup open with the reason", async () => {
  backend({
    cast_vote: () => {
      throw "That vote has ended.";
    },
  });
  view(<VotePopup chat={chatWith(asked)} reload={() => {}} />, GUEST_ME);
  fireEvent.click(button("Fade"));
  await waitFor(() => expect(within(voteDialog()!).getByRole("alert").textContent).toBe("That vote has ended."));
  expect(button("Fade").disabled).toBe(false);
});

test("Not now sets the vote aside, shows the next, and the line's Vote button brings it back", () => {
  const second: OpenVote = { ...asked, id: 3, message_id: 6, question: DANIEL_ASKS.text, name: "Priya" };
  view(<SharedChat chat={chatWith(asked, second)} reload={() => {}} />, GUEST_ME);
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
  fireEvent.click(button("Not now"));
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Priya asks you to vote");
  fireEvent.click(button("Not now"));
  expect(voteDialog()).toBeNull();
  fireEvent.click(within(lineOf(PRIYA_ASKS.text)).getByRole("button", { name: "Vote" }));
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
  act(() => {
    dispatchEvent(new CustomEvent(VOTE_EVENT, { detail: 99 }));
  });
  expect(within(voteDialog()!).getByRole("heading").textContent).toBe("Will asks you to vote");
});

test("the drawer asks for a vote whether it is open or not, and the open drawer asks only once", () => {
  drawer({ chat: chatWith(asked) });
  expect(document.getElementById("chat")).toBeNull();
  expect(voteDialog()!.open).toBe(true);
  cleanup();
  drawer({ chat: chatWith(asked), open: true });
  expect(document.querySelectorAll("dialog[aria-labelledby='vote-title']")).toHaveLength(1);
});

test("a result line counts each choice, names who chose it, and who did not vote when time ran out", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  const line = document.querySelector(".chat-vote")!;
  expect(line.querySelector(".chat-meta")!.textContent).toBe(`Will vote result · time ran out ${hhmm(RESULT.at)}`);
  expect(line.querySelector(".vote-question")!.textContent).toBe(RESULT.vote!.question);
  expect([...line.querySelectorAll(".vote-tallies li")].map((li) => li.textContent)).toEqual(["Yes 2 votes Will, Priya", "No 0 votes "]);
  expect(line.querySelector(".vote-missed")!.textContent).toBe("Did not vote: Daniel");
});

test("a result everyone voted in says so and names nobody missing; a result line with no result shows only its heading", () => {
  const everyone = { ...RESULT, id: 20, vote: { ...RESULT.vote!, timed_out: false, missed: [] } };
  const empty = { ...RESULT, id: 21, vote: null };
  view(<SharedChat chat={{ ...FULL, messages: [everyone, empty], votes: [] }} reload={() => {}} />);
  const [done, bare] = document.querySelectorAll(".chat-vote");
  expect(done.querySelector(".chat-meta")!.textContent).toContain("vote result · everyone voted");
  expect(done.querySelector(".vote-missed")).toBeNull();
  expect(bare.querySelector(".vote-question")).toBeNull();
  expect(bare.querySelector(".chat-meta")!.textContent).toContain("vote result · everyone voted");
});

// Images in the chat: saved on the Mac as they are added, sent as their paths after the text, and shown in the message.
const SAVED = "/Users/me/Library/Application Support/dev.harness.desktop/attachments/cat.png";
const png = () => new File([new Uint8Array([1, 2, 3])], "cat.png", { type: "image/png" });
const pasteImage = (files: File[]) => fireEvent.paste(screen.getByRole("textbox", { name: "Message" }), { clipboardData: { files } });
function withObjectUrls() {
  URL.createObjectURL = vi.fn(() => "blob:1");
  URL.revokeObjectURL = vi.fn();
}

test("a pasted image is saved, blocks Send while it uploads, and is sent as its path, with no text needed", async () => {
  withObjectUrls();
  let save!: (path: string) => void;
  backend({ save_attachment: () => new Promise((r) => (save = r)) });
  view(<SharedChat chat={FULL} reload={() => {}} />);
  pasteImage([png()]);
  await waitFor(() => expect(calls("save_attachment")).toEqual([new Uint8Array([1, 2, 3])]));
  expect(button("Uploading…").disabled).toBe(true);
  await act(async () => save(SAVED));
  expect(screen.getByText("Ready")).toBeTruthy();
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ text: SAVED }]));
  await waitFor(() => expect(screen.queryByText("Ready")).toBeNull());
});

test("a guest pastes an image and sends it after their text", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  view(<SharedChat chat={FULL} reload={() => {}} />, GUEST_ME);
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "look" } });
  pasteImage([png()]);
  await screen.findByText("Ready");
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ text: `look\n\n${SAVED}` }]));
});

test("an image the Mac refuses says why and is not sent", async () => {
  withObjectUrls();
  backend({ save_attachment: () => Promise.reject("This image is larger than 10 MB.") });
  view(<SharedChat chat={FULL} reload={() => {}} />, GUEST_ME);
  pasteImage([png()]);
  expect((await screen.findByRole("alert")).textContent).toBe("Not added: This image is larger than 10 MB.");
  expect(button("Send").disabled).toBe(true);
});

test("pasting text leaves it to the field, and nothing is saved", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  pasteImage([new File(["hi"], "notes.txt", { type: "text/plain" })]);
  expect(calls("save_attachment")).toEqual([]);
});

test("an image dropped on the message box is added; any other file dropped is left to the browser", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  view(<SharedChat chat={FULL} reload={() => {}} />);
  const form = screen.getByRole("textbox", { name: "Message" }).closest("form")!;
  expect(fireEvent.dragOver(form)).toBe(false);
  expect(fireEvent.drop(form, { dataTransfer: { files: [new File(["hi"], "notes.txt", { type: "text/plain" })] } })).toBe(true);
  expect(calls("save_attachment")).toEqual([]);
  expect(fireEvent.drop(form, { dataTransfer: { files: [png()] } })).toBe(false);
  await screen.findByText("Ready");
  fireEvent.click(button("Remove image 1"));
  expect(screen.queryByText("Ready")).toBeNull();
});

test("a message's images show under its text, read from the Mac, for the owner and for a guest", async () => {
  for (const me of [OWNER_ME, GUEST_ME]) {
    backend({ read_attachment: ({ name }: { name: string }) => `data:image/png;base64,${name}` });
    const chat: Chat = { ...FULL, messages: [{ id: 1, author: "owner", name: "Will", text: `T12 broke\n\n${SAVED}`, at: "2026-12-01T09:00:00Z", kind: "message", delivery: null, vote: null }] };
    const { unmount } = view(<SharedChat chat={chat} reload={() => {}} />, me);
    const image = (await screen.findByRole("img", { name: "Sent image" })) as HTMLImageElement;
    expect(image.src).toBe("data:image/png;base64,cat.png");
    expect(screen.getByRole("link", { name: "T12" })).toBeTruthy();
    expect(screen.queryByText(SAVED)).toBeNull();
    unmount();
  }
});

test("a message of images alone has no text block", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  const chat: Chat = { ...FULL, messages: [{ id: 1, author: "owner", name: "Will", text: SAVED, at: "2026-12-01T09:00:00Z", kind: "message", delivery: null, vote: null }] };
  view(<SharedChat chat={chat} reload={() => {}} />);
  await screen.findByRole("img", { name: "Sent image" });
  expect(document.querySelector(".chat-text .md")).toBeNull();
});

test("the list scrolls to the bottom again once a message's image has loaded", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  const scrollTo = vi.fn();
  HTMLElement.prototype.scrollTo = scrollTo;
  const chat: Chat = { ...FULL, messages: [{ id: 1, author: "owner", name: "Will", text: SAVED, at: "2026-12-01T09:00:00Z", kind: "message", delivery: null, vote: null }] };
  view(<SharedChat chat={chat} reload={() => {}} />);
  const image = await screen.findByRole("img", { name: "Sent image" });
  scrollTo.mockClear();
  fireEvent.load(image);
  expect(scrollTo).toHaveBeenCalledTimes(1);
  delete (HTMLElement.prototype as Partial<HTMLElement>).scrollTo;
});
