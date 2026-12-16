// The chats (chat.tsx): their helpers, their polling, the tabs, the context row, the desktop and phone views for the
// owner and for a guest, and every call they make, with Tauri's back end mocked.
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  CHAT_POLL_MS,
  CHAT_VIEW_EVENT,
  ChatButton,
  ChatDrawer,
  NO_CHATS,
  SharedChat,
  ShownPaneContext,
  chatPeople,
  chatShown,
  chatShownIn,
  contextProjects,
  rememberChatShown,
  followView,
  hhmm,
  logKey,
  placeholder,
  tone,
  useChatUnread,
  useChats,
  useFollowView,
  useSharedChat,
  useShowPane,
  useShownPane,
  VOTE_EVENT,
  VotePopup,
  looksLikeQuestion,
  votes,
  withQueueLinks,
  type Chat,
  type ChatInfo,
  type ChatList,
  type SharedChatState,
  type OpenVote,
  type ShownPane,
} from "./chat";
import { CHATS, GUEST_ME, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "./mock/shared";
import { makeItem, makePr, makePrDiff, makeProject } from "./mock/fixtures";
import { BriefView } from "./queue";
import { ArchivedItemView, MetricsPane } from "./metrics";
import { BranchFileDiff, DiffView } from "./diff";
import { ArtifactView, FileView } from "./files";
import { LogView } from "./log";
import { itemTitle, type ArchivedItem } from "./util";
import { MeContext, type Whoami } from "./sharing";
import { phoneLayout, QUEUE_LINK, usePhone } from "./util";

// jsdom has no ResizeObserver, which the artifact, log and pull request panes watch their size with.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// `transcript_log`'s answer for a transcript with no lines.
const EMPTY_LOG = { entries: [], start: 0, end: 0 };
type Handler = (args: any) => unknown;
// Each command answers from `handlers`, and a transcript with no lines by default. Unlisted commands resolve to undefined.
function backend(over: Record<string, Handler> = {}) {
  const handlers: Record<string, Handler> = { transcript_log: () => EMPTY_LOG, ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

const INVITES = [
  { login: "daniel@adeptmind.ai", name: "Daniel", added_at: "2026-12-01 09:00:00" },
  { login: "priya@adeptmind.ai", name: "Priya", added_at: "2026-12-01 09:00:00" },
];
const [QUEUE_JUMP, BILLING, SITE, WEEKLY] = CHATS.map((c) => c.info);
const FULL: Chat = { chat: QUEUE_JUMP, messages: CHATS[0].messages, invites: INVITES, votes: CHATS[0].votes };
const LIST: ChatList = { chats: [QUEUE_JUMP, BILLING, SITE], sharing: true };
const PROJECTS = [
  { id: "harness", name: "Harness" },
  { id: "api", name: "Billing API" },
  { id: "site", name: "Site" },
];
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

// The chats' state as useSharedChat gives it, with the open tab on Queue jump and every action a mock.
function stub(over: Partial<SharedChatState> = {}): SharedChatState {
  return {
    list: LIST,
    current: QUEUE_JUMP,
    chat: FULL,
    pick: vi.fn(),
    rename: vi.fn(async () => null),
    reload: vi.fn(),
    fold: { open: true, toggle: vi.fn() },
    on: true,
    showing: true,
    open: false,
    setOpen: vi.fn(),
    back: false,
    unread: 0,
    unreadBy: {},
    leave: vi.fn(),
    reopen: vi.fn(),
    focus: QUEUE_JUMP,
    ...over,
  };
}

// The open tab's chat with nothing in it yet, its tab last when the list lacks it.
const empty = (chat: ChatInfo = SITE) => stub({ list: { ...LIST, chats: [...LIST.chats.filter((c) => c.id !== chat.id), chat] }, current: chat, chat: { chat, messages: [], invites: [], votes: [] } });

function chat(shared: SharedChatState, me: Whoami = OWNER_ME, more: { drawer?: boolean; selected?: string | null; onProject?: (id: string) => void; shown?: ShownPane | null } = {}) {
  const { shown = SHOWN, onProject = () => {}, ...rest } = more;
  return view(<SharedChat shared={shared} projects={PROJECTS} onProject={onProject} {...rest} />, me, shown);
}

function asPhone(run: () => void) {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    run();
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
}

// The mock back end with the three chats, as `me` sees them.
function live(me: Whoami = OWNER_ME, sharing = true) {
  const s = makeShared(me, PEOPLE, undefined, CHATS);
  s.sharing = sharing;
  backend(sharedAnswers(s));
  return s;
}

test("the owner sees the chats unless sharing is switched off; a guest always does", () => {
  expect(chatShown(OWNER_ME, NO_CHATS)).toBe(false);
  expect(chatShown(OWNER_ME, LIST)).toBe(true);
  expect(chatShown(GUEST_ME, NO_CHATS)).toBe(true);
});

test("a chat's projects are named in its order, leaving out any this window cannot see", () => {
  expect(contextProjects({ ...BILLING, projects: ["api", "gone", "harness"] }, PROJECTS)).toEqual([PROJECTS[1], PROJECTS[0]]);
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


test("what a chat showed is kept per chat, the records of chats gone are dropped, and a broken record reads as none", () => {
  localStorage.clear();
  const chats = [{ id: 1 }, { id: 2 }] as ChatInfo[];
  expect(chatShownIn(1)).toBeNull();
  rememberChatShown(1, { project: "p1", view: null, brief: 8, showBrief: true }, chats);
  rememberChatShown(2, { project: "p2", view: { session: "project", metrics: true }, brief: null, showBrief: false }, chats);
  expect(chatShownIn(1)).toEqual({ project: "p1", view: null, brief: 8, showBrief: true });
  expect(chatShownIn(2)?.view).toEqual({ session: "project", metrics: true });
  rememberChatShown(2, { project: "p3", view: null, brief: null, showBrief: false }, [chats[1]]);
  expect(chatShownIn(1)).toBeNull();
  expect(chatShownIn(2)?.project).toBe("p3");
  localStorage.setItem("chatShown", JSON.stringify({ 1: { project: 5 } }));
  expect(chatShownIn(1)).toBeNull();
  localStorage.setItem("chatShown", "null");
  expect(chatShownIn(1)).toBeNull();
  localStorage.setItem("chatShown", "{");
  expect(chatShownIn(1)).toBeNull();
  const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  expect(() => rememberChatShown(1, { project: "p1", view: null, brief: null, showBrief: false }, chats)).not.toThrow();
  setItem.mockRestore();
  localStorage.clear();
});

test("the chats are listed and the first one's messages read at once; picking a tab keeps it and reads that chat", async () => {
  live();
  const { result } = renderHook(() => useChats());
  expect(result.current.list).toBe(NO_CHATS);
  expect(result.current.current).toBeNull();
  expect(result.current.chat).toBeNull();
  await waitFor(() => expect(result.current.chat?.chat.id).toBe(1));
  expect(result.current.list.chats.map((c) => c.title)).toEqual(["Queue jump", "Billing launch", "Site copy", "Weekly review"]);
  act(() => result.current.pick(2));
  expect(localStorage.getItem("chatTab")).toBe("2");
  expect(result.current.current?.id).toBe(2);
  // The read of Queue jump still held is not Billing launch's.
  expect(result.current.chat).toBeNull();
  await waitFor(() => expect(result.current.chat?.messages.map((m) => m.id)).toEqual([5, 9, 10, 11]));
  expect(calls("chat_messages").at(-1)).toEqual({ chat: 2 });
});

test("the tab kept from before is open at the start, and one whose chat has ended gives way to the first", async () => {
  live();
  localStorage.setItem("chatTab", "3");
  const kept = renderHook(() => useChats());
  await waitFor(() => expect(kept.result.current.current?.id).toBe(3));
  kept.unmount();
  localStorage.setItem("chatTab", "9");
  const gone = renderHook(() => useChats());
  await waitFor(() => expect(gone.result.current.current?.id).toBe(1));
});

test("the chats are read every 3 seconds and again on reload; a failed read keeps the last, and none follow unmounting", async () => {
  vi.useFakeTimers();
  let answer: () => ChatList = () => LIST;
  backend({ list_chats: () => answer(), chat_messages: () => FULL });
  const { result, unmount } = renderHook(() => useChats());
  await act(async () => {});
  expect(result.current.list).toEqual(LIST);
  answer = () => {
    throw "offline";
  };
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS));
  expect(calls("list_chats")).toHaveLength(2);
  expect(result.current.list).toEqual(LIST);
  answer = () => NO_CHATS;
  await act(async () => result.current.reload());
  expect(calls("list_chats")).toHaveLength(3);
  expect(result.current.list).toEqual(NO_CHATS);
  expect(result.current.current).toBeNull();
  unmount();
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS * 2));
  expect(calls("list_chats")).toHaveLength(3);
});

test("a read that answers after the chats are gone changes nothing", async () => {
  let answer!: (l: ChatList) => void;
  backend({ list_chats: () => new Promise<ChatList>((r) => (answer = r)) });
  const { result, unmount } = renderHook(() => useChats());
  unmount();
  await act(async () => answer(LIST));
  expect(result.current.list).toBe(NO_CHATS);
});

test("a view a chat's Claude shows is sent to the app once, and not the one the chat had when first read", () => {
  const heard = vi.fn();
  const listen = (e: Event) => heard((e as CustomEvent).detail);
  addEventListener(CHAT_VIEW_EVENT, listen);
  const brief = { kind: "brief" as const, key: "103" };
  const { rerender } = renderHook(({ chat }: { chat: ChatInfo | null }) => useFollowView(chat), { initialProps: { chat: { ...QUEUE_JUMP, view: brief, view_seq: 2 } as ChatInfo | null } });
  rerender({ chat: { ...QUEUE_JUMP, view: brief, view_seq: 2 } });
  expect(heard).not.toHaveBeenCalled();
  rerender({ chat: { ...QUEUE_JUMP, view: { kind: "project", key: "harness" }, view_seq: 3 } });
  expect(heard.mock.calls).toEqual([[{ kind: "project", key: "harness" }]]);
  rerender({ chat: { ...QUEUE_JUMP, view: null, view_seq: 4 } });
  rerender({ chat: { ...BILLING, view: brief, view_seq: 7 } });
  rerender({ chat: null });
  expect(heard).toHaveBeenCalledTimes(1);
  followView(brief);
  expect(heard).toHaveBeenLastCalledWith(brief);
  removeEventListener(CHAT_VIEW_EVENT, listen);
});

// Chats as the back end lists them, each with its newest lines.
const recentOf = (id: number, lines: [number, string][]): ChatInfo => ({ ...CHATS[id - 1].info, recent: lines.map(([i, author]) => ({ id: i, author })) });

test("unread counts others' lines in each chat since it was last open, and the open chat's lines are marked seen", () => {
  const first = [recentOf(1, [[1, "daniel@adeptmind.ai"], [2, "claude"], [3, "priya@adeptmind.ai"]]), recentOf(2, [[5, "owner"], [9, "priya@adeptmind.ai"]]), recentOf(3, [])];
  localStorage.setItem("chatSeen:2", "5");
  const { result, rerender } = renderHook(({ chats, open }: { chats: ChatInfo[]; open: number | null }) => useChatUnread(chats, GUEST_ME, open), { initialProps: { chats: first, open: null as number | null } });
  expect(result.current).toEqual({ byChat: { 1: 2, 2: 1, 3: 0 }, total: 3 });
  rerender({ chats: first, open: 1 });
  expect(result.current).toEqual({ byChat: { 1: 0, 2: 1, 3: 0 }, total: 1 });
  expect(localStorage.getItem("chatSeen:1")).toBe("3");
  const later = [recentOf(1, [[3, "priya@adeptmind.ai"], [12, "owner"]]), ...first.slice(1)];
  rerender({ chats: later, open: null });
  expect(result.current.byChat[1]).toBe(1);
  rerender({ chats: later, open: 3 });
  expect(result.current.total).toBe(2);
  expect(localStorage.getItem("chatSeen:3")).toBeNull();
  rerender({ chats: later, open: 9 });
  expect(result.current.total).toBe(2);
});

function sharedHook(embedded: boolean, me: Whoami = GUEST_ME, sharing = true) {
  const openQueue = vi.fn();
  const closeQueue = vi.fn();
  live(me, sharing);
  const hook = renderHook(() => useSharedChat(me, embedded, openQueue, closeQueue));
  return { ...hook, openQueue, closeQueue };
}

test("in a drawer, leaving for an item opens the queue and leaves Back to chat, which reopens the chat", async () => {
  const { result, openQueue, closeQueue } = sharedHook(false);
  // Daniel has not read the others' five lines in Queue jump nor three in Billing launch.
  await waitFor(() => expect(result.current.unread).toBe(8));
  expect(result.current.unreadBy).toEqual({ 1: 5, 2: 3 });
  expect(result.current.on).toBe(true);
  expect(result.current.focus).toBeNull();
  act(() => result.current.setOpen(true));
  expect(result.current.unreadBy).toEqual({ 1: 0, 2: 3 });
  expect(result.current.unread).toBe(3);
  expect(result.current.focus?.id).toBe(1);
  act(() => result.current.leave("queue"));
  expect(result.current.open).toBe(false);
  expect(result.current.back).toBe(true);
  expect(openQueue).toHaveBeenCalled();
  act(() => result.current.reopen());
  expect(closeQueue).toHaveBeenCalled();
  expect(result.current.open).toBe(true);
  expect(result.current.back).toBe(false);
});

test("under the queue, the chat is open until minimised, which is kept; while open its projects are the focus", async () => {
  const { result, openQueue } = sharedHook(true, OWNER_ME);
  await waitFor(() => expect(result.current.chat?.chat.id).toBe(1));
  // The owner's open Queue jump is read; Billing launch has three lines from others.
  await waitFor(() => expect(result.current.unreadBy).toEqual({ 1: 0, 2: 3, 3: 0, 4: 0 }));
  expect(result.current.focus?.id).toBe(1);
  act(() => result.current.fold.toggle());
  expect(result.current.fold.open).toBe(false);
  expect(result.current.focus).toBeNull();
  expect(localStorage.getItem("chatOpen")).toBe("0");
  act(() => result.current.fold.toggle());
  expect(localStorage.getItem("chatOpen")).toBe("1");
  act(() => result.current.leave("pane"));
  expect(openQueue).not.toHaveBeenCalled();
  expect(result.current.back).toBe(true);
});

test("with sharing switched off, the owner has no chats and nothing in focus", async () => {
  const { result } = sharedHook(true, OWNER_ME, false);
  await waitFor(() => expect(result.current.list.chats).toHaveLength(4));
  expect(result.current.on).toBe(false);
  expect(result.current.focus).toBeNull();
});

test("an open All chat is never the focus, as it has every project", async () => {
  localStorage.setItem("chatTab", String(WEEKLY.id));
  const { result } = sharedHook(true, OWNER_ME);
  await waitFor(() => expect(result.current.current?.id).toBe(WEEKLY.id));
  expect(result.current.fold.open).toBe(true);
  expect(result.current.focus).toBeNull();
});

test("the owner's chat has New chat in its header, a tab for each chat, the open one with its people, its context and an end button, and every message", () => {
  chat(stub());
  expect(within(document.querySelector(".chat-head")!).getByRole("button", { name: "New chat" })).toBeTruthy();
  expect(within(document.querySelector(".chat-tabs")!).queryByRole("button", { name: "New chat" })).toBeNull();
  const tabs = screen.getAllByRole("tab");
  expect(tabs.map((t) => t.textContent)).toEqual(["Queue jump", "Billing launch", "Site copy"]);
  expect(tabs.map((t) => t.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
  expect(tabs.every((t) => t.querySelector("svg.icon"))).toBe(true);
  const open = tabs[0].parentElement!;
  expect(open.getAttribute("data-selected")).toBe("true");
  expect([...open.querySelectorAll(".chat-tab-icon")].map((b) => b.getAttribute("aria-label"))).toEqual(["People in Queue jump: 4", "Chat context: Harness", "End Queue jump"]);
  expect([...open.querySelectorAll(".chat-tab-icon")].map((b) => b.textContent)).toEqual(["4", "1", "×"]);
  expect(button("Chat context: Harness").title).toBe("Chat context: Harness");
  expect(tabs[1].parentElement!.querySelector(".chat-tab-icon")).toBeNull();
  expect(document.querySelector(".chat-bar")).toBeNull();
  expect(document.querySelectorAll(".chat-line")).toHaveLength(7);
  expect(screen.getByRole("link", { name: "T103" }).getAttribute("href")).toBe(`${QUEUE_LINK}103`);
  expect(button("Send to Claude in Queue jump with Daniel")).toBeTruthy();
  expect((screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement).placeholder).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(document.querySelector(".resize-handle.bottom")).toBeTruthy();
  expect(document.querySelector(".chat-empty")).toBeNull();
});

test("a tab with unread lines has a red dot naming how many, and one with none has no dot", () => {
  chat(stub({ unreadBy: { 1: 0, 2: 3 } }));
  const [queueJump, billing, site] = screen.getAllByRole("tab");
  expect(queueJump.querySelector(".chat-tab-dot")).toBeNull();
  expect(within(billing).getByRole("img", { name: "3 unread" }).className).toBe("chat-tab-dot");
  expect(site.querySelector(".chat-tab-dot")).toBeNull();
});

test("the open tab's buttons do not pick the tab", () => {
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  fireEvent.click(button("Chat context: Harness"));
  expect(shared.pick).not.toHaveBeenCalled();
});

test("a tab opens its chat", () => {
  const shared = stub();
  chat(shared);
  fireEvent.click(screen.getByRole("tab", { name: "Billing launch" }));
  expect(shared.pick).toHaveBeenCalledWith(2);
});

const tab = (name: string) => screen.getByRole("tab", { name }) as HTMLButtonElement;
const nameField = () => screen.getByRole("textbox", { name: "Chat name" }) as HTMLInputElement;

test("the owner's double click on a tab opens a field with its name; Enter renames the chat and gives the tab back its focus", async () => {
  const shared = stub();
  chat(shared);
  fireEvent.doubleClick(tab("Billing launch"));
  expect(screen.queryByRole("tab", { name: "Billing launch" })).toBeNull();
  expect(nameField().value).toBe("Billing launch");
  expect(document.activeElement).toBe(nameField());
  fireEvent.change(nameField(), { target: { value: "Billing v2" } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await waitFor(() => expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull());
  expect(shared.rename).toHaveBeenCalledWith(2, "Billing v2");
  expect(document.activeElement).toBe(tab("Billing launch"));
});

test("F2 on the owner's tab opens the field, and Escape closes it without renaming", () => {
  const shared = stub();
  chat(shared);
  fireEvent.keyDown(tab("Site copy"), { key: "F2" });
  fireEvent.change(nameField(), { target: { value: "Never saved" } });
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
  expect(shared.rename).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(tab("Site copy"));
  // Other keys on a tab do nothing.
  fireEvent.keyDown(tab("Site copy"), { key: "Enter" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
});

test("a rename that fails keeps the field open with the error", async () => {
  const shared = stub({ rename: vi.fn(async () => "A chat needs a name.") });
  chat(shared);
  fireEvent.doubleClick(tab("Queue jump"));
  fireEvent.change(nameField(), { target: { value: "  " } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await waitFor(() => expect(screen.getByText("A chat needs a name.")).toBeTruthy());
  expect(nameField().getAttribute("aria-invalid")).toBe("true");
  expect(shared.rename).toHaveBeenCalledWith(1, "  ");
});

test("a guest's double click or F2 on a tab does not open the field", () => {
  const shared = stub();
  chat(shared, GUEST_ME);
  fireEvent.doubleClick(tab("Billing launch"));
  fireEvent.keyDown(tab("Billing launch"), { key: "F2" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
  expect(shared.rename).not.toHaveBeenCalled();
});

test("renaming a chat calls rename_chat and shows the new name at once; a refusal answers its error and keeps the name", async () => {
  live();
  const { result } = renderHook(() => useChats());
  await waitFor(() => expect(result.current.list.chats).toHaveLength(4));
  let answer: string | null = "";
  await act(async () => void (answer = await result.current.rename(2, " Billing v2 ")));
  expect(answer).toBeNull();
  expect(calls("rename_chat")).toEqual([{ chat: 2, title: " Billing v2 " }]);
  expect(result.current.list.chats.map((c) => c.title)).toEqual(["Queue jump", "Billing v2", "Site copy", "Weekly review"]);
  await act(async () => void (answer = await result.current.rename(2, " ")));
  expect(answer).toBe("A chat needs a name.");
  expect(result.current.list.chats[1].title).toBe("Billing v2");
});

test("a rename answered before the chats are first read changes nothing", async () => {
  backend({ rename_chat: () => QUEUE_JUMP, list_chats: () => new Promise(() => {}) });
  const { result } = renderHook(() => useChats());
  await act(async () => void (await result.current.rename(1, "Queue jump")));
  expect(result.current.list).toBe(NO_CHATS);
});

test("a guest's chat has no New chat, no project editor, no Add people, no Remove and no end button", () => {
  chat(stub(), GUEST_ME);
  for (const name of ["New chat", "End Queue jump"]) expect(screen.queryByRole("button", { name })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  expect(screen.getByText("Will can send this to Claude")).toBeTruthy();
  fireEvent.click(button("People in Queue jump: 4"));
  const people = peopleDialog()!;
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.textContent)).toEqual(["Daniel", "Priya", "Will", "Claude"]);
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.getAttribute("title"))).toEqual([null, null, "host", "the chat's Claude"]);
  expect(within(people).queryByRole("button", { name: /^Remove/ })).toBeNull();
  expect(within(people).queryByRole("button", { name: "Add people" })).toBeNull();
  fireEvent.click(within(people).getByRole("button", { name: "Done" }));
  expect(peopleDialog()).toBeNull();
  fireEvent.click(button("Chat context: Harness"));
  expect(contextDialog()).toBeNull();
  expect(within(projectsDialog()!).getByRole("heading").textContent).toBe("Projects in Queue jump");
});

test("a chat with no projects cannot be shared yet, and says so", () => {
  chat(empty({ ...SITE, projects: [] }));
  expect(button("Chat context: no projects").textContent).toBe("0");
  expect(screen.getByText("Add a project to the chat to invite people to it. They read only the projects in it.")).toBeTruthy();
  fireEvent.click(button("People in Site copy: 2"));
  expect(within(peopleDialog()!).queryByRole("button", { name: "Add people" })).toBeNull();
});

test("an All chat's context button says All, people can be added, and it asks for no project", () => {
  chat(empty(WEEKLY));
  expect(button("Chat context: All projects").textContent).toBe("All");
  expect(screen.getByText("Nobody is invited yet. Add people on your Tailscale network with the person button on this chat's tab; they read this chat's projects and chat here.")).toBeTruthy();
  fireEvent.click(button("People in Weekly review: 2"));
  expect(within(peopleDialog()!).getByRole("button", { name: "Add people" })).toBeTruthy();
});

test("with no chats, the owner is told to start one and a guest that they are in none; neither can send", () => {
  const none = { list: { chats: [], sharing: true }, current: null, chat: null, focus: null };
  const owner = chat(stub(none));
  expect(screen.getByText("No chats yet. Start one with New chat, about the projects you pick.")).toBeTruthy();
  expect(document.querySelector(".chat-context")).toBeNull();
  expect(document.querySelector(".chat-send")).toBeNull();
  expect(document.querySelector(".chat-bar")).toBeNull();
  expect(button("New chat")).toBeTruthy();
  owner.unmount();
  chat(stub(none), GUEST_ME);
  expect(screen.getByText("You are not in any chat.")).toBeTruthy();
});

test("the owner's chat with projects, nobody invited and no messages says how to invite", () => {
  chat(empty());
  expect(screen.getByText("Nobody is invited yet. Add people on your Tailscale network with the person button on this chat's tab; they read this chat's projects and chat here.")).toBeTruthy();
});

test("on the phone, the empty chat says to invite from the Mac, and people cannot be added", () =>
  asPhone(() => {
    chat(empty());
    expect(screen.getByText("Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac.")).toBeTruthy();
    fireEvent.click(button("People in Site copy: 2"));
    expect(within(peopleDialog()!).queryByRole("button", { name: "Add people" })).toBeNull();
  }));

test("the empty-chat hint is gone once someone is invited, once there are messages, for a guest, and before the chat is read", () => {
  const hint = () => document.querySelector(".chat-empty");
  const cases: [SharedChatState, Whoami][] = [
    [stub({ current: SITE, chat: { chat: SITE, messages: [], invites: INVITES, votes: [] } }), OWNER_ME],
    [stub({ current: SITE, chat: { chat: SITE, messages: FULL.messages, invites: [], votes: [] } }), OWNER_ME],
    [empty(), GUEST_ME],
  ];
  for (const [shared, me] of cases) {
    chat(shared, me).unmount();
    expect(hint()).toBeNull();
  }
  chat(stub({ current: SITE, chat: null }));
  expect(hint()).toBeTruthy();
});

test("a guest's context button lists the chat's projects, each opening; from the drawer it also leaves the chat for the pane", () => {
  const onProject = vi.fn();
  const shared = stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } });
  const first = chat(shared, GUEST_ME, { onProject });
  fireEvent.click(button("Chat context: Harness, Billing API"));
  expect([...projectsDialog()!.querySelectorAll(".chat-project")].map((b) => b.textContent)).toEqual(["Harness", "Billing API"]);
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Billing API" }));
  expect(onProject).toHaveBeenCalledWith("api");
  expect(projectsDialog()).toBeNull();
  expect(shared.leave).not.toHaveBeenCalled();
  first.unmount();
  chat(shared, GUEST_ME, { onProject, drawer: true });
  fireEvent.click(button("Chat context: Harness, Billing API"));
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Harness" }));
  expect(shared.leave).toHaveBeenCalledWith("pane");
});

test("a guest's All chat lists every project, and one with none says so", () => {
  const all = chat(empty(WEEKLY), GUEST_ME);
  fireEvent.click(button("Chat context: All projects"));
  expect([...projectsDialog()!.querySelectorAll(".chat-project")].map((b) => b.textContent)).toEqual(["Harness", "Billing API", "Site"]);
  all.unmount();
  chat(empty({ ...SITE, projects: [] }), GUEST_ME);
  fireEvent.click(button("Chat context: no projects"));
  expect(within(projectsDialog()!).getByText("This chat has no projects yet.")).toBeTruthy();
  fireEvent.click(within(projectsDialog()!).getByRole("button", { name: "Done" }));
  expect(projectsDialog()).toBeNull();
});

test("following an item out of the chat leaves for the queue; other clicks do not", () => {
  const shared = stub();
  chat(shared);
  const queueLink = screen.getByRole("link", { name: "T103" });
  queueLink.addEventListener("click", (e) => e.preventDefault());
  fireEvent.click(queueLink);
  expect(shared.leave).toHaveBeenCalledWith("queue");
  fireEvent.click(screen.getByText("Good, I'll ask for that test."));
  expect(shared.leave).toHaveBeenCalledTimes(1);
});

test("Send to Claude types Claude's answer into the shown conversation's pane; with no pane there is no button", async () => {
  const shared = stub();
  const first = chat(shared);
  fireEvent.click(button("Send to Claude in Queue jump with Daniel"));
  await waitFor(() => expect(shared.reload).toHaveBeenCalled());
  expect(calls("send_chat_to_claude")).toEqual([{ id: 2, pane: "%3" }]);
  first.unmount();
  const second = chat(stub(), OWNER_ME, { shown: { ...SHOWN, pane: null } });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  second.unmount();
  chat(stub(), OWNER_ME, { shown: null });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});

test("a message is posted to the open chat and the box emptied; one that fails stays, with the error, until the next works", async () => {
  let fails = true;
  backend({
    post_chat: () => {
      if (fails) throw "The chat is closed.";
    },
  });
  const shared = stub();
  chat(shared);
  const input = screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(input, { target: { value: "hi" } });
  fireEvent.click(button("Send"));
  await screen.findByRole("alert");
  expect(screen.getByRole("alert").textContent).toBe("The chat is closed.");
  expect(input.value).toBe("hi");
  expect(shared.reload).not.toHaveBeenCalled();
  fails = false;
  fireEvent.click(button("Send"));
  await waitFor(() => expect(input.value).toBe(""));
  expect(calls("post_chat")).toEqual([
    { chat: 1, text: "hi" },
    { chat: 1, text: "hi" },
  ]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(shared.reload).toHaveBeenCalledTimes(1);
});

test("the people button lists the people and Claude; the owner removes a person invited, and the list stays open", async () => {
  backend({ remove_invite: () => {} });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  const people = peopleDialog()!;
  expect(people.open).toBe(true);
  expect(document.activeElement).toBe(within(people).getByRole("button", { name: "Done" }));
  expect(within(people).getByRole("heading").textContent).toBe("People in Queue jump");
  expect([...people.querySelectorAll(".chat-chip")].map((c) => `${c.firstChild!.textContent} ${c.className}`)).toEqual(["Daniel chat-chip tone-guest-0", "Priya chat-chip tone-guest-1", "Will chat-chip tone-owner", "Claude chat-chip tone-claude"]);
  expect([...people.querySelectorAll(".chat-chip")].map((c) => c.querySelector("button")?.getAttribute("aria-label") ?? null)).toEqual(["Remove Daniel", "Remove Priya", null, null]);
  expect(within(people).queryByRole("button", { name: "Remove Will" })).toBeNull();
  const remove = within(people).getByRole("button", { name: "Remove Priya" });
  expect(remove.closest(".chat-chip")!.firstChild!.textContent).toBe("Priya");
  fireEvent.click(remove);
  await waitFor(() => expect(shared.reload).toHaveBeenCalled());
  expect(calls("remove_invite")).toEqual([{ chat: 1, login: "priya@adeptmind.ai" }]);
  expect(peopleDialog()).toBe(people);
});

test("Add people opens the Invite dialog for the open chat, and closing it reloads the chats and goes back to the list", async () => {
  backend({ tailnet_people: () => [] });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  fireEvent.click(within(peopleDialog()!).getByRole("button", { name: "Add people" }));
  expect(peopleDialog()).toBeNull();
  const dialog = document.querySelector("dialog.invite") as HTMLDialogElement;
  await waitFor(() => expect(calls("tailnet_people")).toEqual([{ chat: 1 }]));
  act(() => dialog.close());
  expect(shared.reload).toHaveBeenCalled();
  expect(document.querySelector("dialog.invite")).toBeNull();
  expect(peopleDialog()!.open).toBe(true);
});

const peopleDialog = () => document.querySelector("dialog[aria-labelledby='chat-people-title']") as HTMLDialogElement | null;
const projectsDialog = () => document.querySelector("dialog[aria-labelledby='chat-projects-title']") as HTMLDialogElement | null;

const contextDialog = () => document.querySelector("dialog[aria-labelledby='chat-context-title']") as HTMLDialogElement | null;
const box = (name: string) => within(contextDialog()!).getByRole("checkbox", { name }) as HTMLInputElement;

const ALL = "All projects, including ones added later";

test("New chat starts with All ticked and the shown project under it; starting it opens its tab, and the header does not fold", async () => {
  const started = { ...SITE, id: 5, title: "Launch", projects: ["harness", "site"] };
  backend({ new_chat: () => started });
  const shared = stub();
  chat(shared, OWNER_ME, { selected: "harness" });
  fireEvent.click(button("New chat"));
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  const dialog = contextDialog()!;
  expect(within(dialog).getByRole("heading").textContent).toBe("New chat");
  expect(box(ALL).checked).toBe(true);
  fireEvent.click(box(ALL));
  expect(box("Harness").checked).toBe(true);
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Title" }), { target: { value: "Launch" } });
  fireEvent.click(box("Site"));
  fireEvent.click(within(dialog).getByRole("button", { name: "Start chat" }));
  await waitFor(() => expect(contextDialog()).toBeNull());
  expect(calls("new_chat")).toEqual([{ title: "Launch", all: false, projects: ["harness", "site"] }]);
  expect(shared.pick).toHaveBeenCalledWith(5);
  expect(shared.reload).toHaveBeenCalled();
});

test("with no project shown, a new chat starts with All and no project under it", () => {
  chat(stub());
  fireEvent.click(button("New chat"));
  expect(box(ALL).checked).toBe(true);
  fireEvent.click(box(ALL));
  expect(PROJECTS.map((p) => box(p.name).checked)).toEqual([false, false, false]);
});

test("the owner's context button opens the project chooser, and editing an All chat opens with All ticked", () => {
  chat(empty(WEEKLY));
  fireEvent.click(button("Chat context: All projects"));
  expect(box(ALL).checked).toBe(true);
});

test("Edit projects opens the open chat's projects, and Cancel changes nothing", () => {
  chat(stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } }));
  fireEvent.click(button("Chat context: Harness, Billing API"));
  expect(within(contextDialog()!).getByRole("heading").textContent).toBe("Projects in Billing launch");
  expect(box(ALL).checked).toBe(false);
  expect(PROJECTS.map((p) => box(p.name).checked)).toEqual([true, true, false]);
  fireEvent.click(within(contextDialog()!).getByRole("button", { name: "Cancel" }));
  expect(contextDialog()).toBeNull();
  expect(calls("set_chat_context")).toEqual([]);
});

test("Edit projects saves the projects ticked in the open chat, then reloads", async () => {
  backend({ set_chat_context: () => ({ ...BILLING, projects: ["harness", "site"] }) });
  const shared = stub({ current: BILLING, chat: { chat: BILLING, messages: [], invites: [], votes: [] } });
  chat(shared);
  fireEvent.click(button("Chat context: Harness, Billing API"));
  fireEvent.click(box("Billing API"));
  fireEvent.click(box("Site"));
  fireEvent.click(within(contextDialog()!).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(contextDialog()).toBeNull());
  expect(calls("set_chat_context")).toEqual([{ chat: BILLING.id, all: false, projects: ["harness", "site"] }]);
  expect(shared.pick).toHaveBeenCalledWith(BILLING.id);
  expect(shared.reload).toHaveBeenCalled();
});

test("a minimised chat's heading shows the unread total in red, and an open one shows none", () => {
  const folded = chat(stub({ unread: 3, fold: { open: false, toggle: vi.fn() } }));
  const heading = button("Collaborate, 3 unread");
  expect(heading.querySelector(".chat-unread")!.textContent).toBe("3");
  folded.unmount();
  chat(stub({ unread: 3 }));
  expect(button("Collaborate").querySelector(".chat-unread")).toBeNull();
});

test("a minimised chat shows only its Collaborate heading, with no New chat, and a click opens it again", () => {
  const shared = stub({ fold: { open: false, toggle: vi.fn() } });
  chat(shared);
  expect(screen.queryByRole("button", { name: "New chat" })).toBeNull();
  expect(document.getElementById("chat")!.getAttribute("data-open")).toBe("false");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(true);
  expect(document.querySelector(".resize-handle.bottom")).toBeNull();
  const heading = button("Collaborate");
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(heading);
  expect(shared.fold.toggle).toHaveBeenCalled();
});

test("the chat's height follows its handle and is kept", () => {
  chat(stub());
  const chatBox = document.getElementById("chat")!;
  expect(chatBox.style.height).toBe("");
  const handle = screen.getByRole("separator", { name: "Collaborate height" });
  fireEvent.keyDown(handle, { key: "ArrowUp" });
  expect(chatBox.style.height).toBe("120px");
  fireEvent.keyDown(handle, { key: "ArrowUp" });
  expect(chatBox.style.height).toBe("130px");
  expect(localStorage.getItem("chatHeight")).toBe("120");
});

test("a kept height is used while the chat is open, and not while it is minimised", () => {
  localStorage.setItem("chatHeight", "250");
  chat(stub()).unmount();
  chat(stub());
  expect(document.getElementById("chat")!.style.height).toBe("250px");
});

test("a minimised chat keeps no height", () => {
  localStorage.setItem("chatHeight", "250");
  chat(stub({ fold: { open: false, toggle: vi.fn() } }));
  expect(document.getElementById("chat")!.style.height).toBe("");
});

test("dragging the top edge sets the chat's height, and ending the drag keeps it", () => {
  chat(stub());
  const handle = screen.getByRole("separator", { name: "Collaborate height" });
  Object.assign(handle, { setPointerCapture: vi.fn(), hasPointerCapture: () => true });
  fireEvent.pointerDown(handle, { pointerId: 1 });
  fireEvent.pointerMove(handle, { pointerId: 1, clientY: innerHeight - 300 });
  expect(document.getElementById("chat")!.style.height).toBe("300px");
  fireEvent.lostPointerCapture(handle, { pointerId: 1 });
  expect(localStorage.getItem("chatHeight")).toBe("300");
});

// The header under the queue, with the chat `from` pixels high, and a mock pointer capture.
function header(shared: SharedChatState, from = 300) {
  chat(shared);
  Object.defineProperty(document.getElementById("chat")!, "offsetHeight", { value: from, configurable: true });
  const head = document.querySelector(".chat-head") as HTMLElement;
  Object.assign(head, { setPointerCapture: vi.fn() });
  return head;
}

test("a click anywhere on the header folds the chat, and a press that moves less than 4 pixels is still a click", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 497 });
  fireEvent.pointerUp(head);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(2);
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(localStorage.getItem("chatHeight")).toBeNull();
});

test("dragging the header captures the pointer from the press, resizes the chat and keeps the height, without folding it", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.pointerDown(head, { button: 0, clientY: 500, pointerId: 1 });
  expect(head.setPointerCapture).toHaveBeenCalledWith(1);
  fireEvent.pointerMove(head, { clientY: 400, pointerId: 1 });
  expect(document.body.classList.contains("resizing")).toBe(true);
  expect(document.getElementById("chat")!.style.height).toBe("400px");
  fireEvent.pointerMove(head, { clientY: 650, pointerId: 1 });
  expect(document.getElementById("chat")!.style.height).toBe("150px");
  fireEvent.pointerUp(head, { pointerId: 1 });
  fireEvent.click(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(document.body.classList.contains("resizing")).toBe(false);
  expect(localStorage.getItem("chatHeight")).toBe("150");
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
});

test("a dragged height stays between 120 pixels and the window less 120", () => {
  const head = header(stub());
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 500 + 1000 });
  expect(document.getElementById("chat")!.style.height).toBe("120px");
  fireEvent.pointerMove(head, { clientY: -5000 });
  expect(document.getElementById("chat")!.style.height).toBe(`${innerHeight - 120}px`);
  fireEvent.pointerCancel(head);
  expect(document.body.classList.contains("resizing")).toBe(false);
});

test("dragging the folded header up opens the chat at the dragged height; dragging it down does nothing", () => {
  const shared = stub({ fold: { open: false, toggle: vi.fn() } });
  const head = header(shared, 24);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 520 });
  fireEvent.pointerUp(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(localStorage.getItem("chatHeight")).toBeNull();
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 200 });
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
  fireEvent.pointerUp(head);
  expect(localStorage.getItem("chatHeight")).toBe("324");
});

test("a drag that ends with no click lets the next click fold the chat", () => {
  const shared = stub();
  const head = header(shared);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 400 });
  fireEvent.pointerUp(head);
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerUp(head);
  fireEvent.click(head);
  expect(shared.fold.toggle).toHaveBeenCalledTimes(1);
});

test("the header does not drag from a right press, from New chat, or with no press", () => {
  const head = header(stub());
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.pointerDown(head, { button: 2, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.pointerDown(button("New chat"), { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(head.setPointerCapture).not.toHaveBeenCalled();
});

test("the drawer's header neither folds nor drags", () => {
  const shared = stub();
  chat(shared, OWNER_ME, { drawer: true });
  const head = document.querySelector(".chat-head") as HTMLElement;
  fireEvent.pointerDown(head, { button: 0, clientY: 500 });
  fireEvent.pointerMove(head, { clientY: 100 });
  fireEvent.click(head);
  expect(shared.fold.toggle).not.toHaveBeenCalled();
  expect(document.getElementById("chat")!.style.height).toBe("");
});

test("the drawer's heading is plain text, its body always open, with no handle and no kept height; on a desktop its people can still be added", () => {
  localStorage.setItem("chatHeight", "300");
  chat(stub({ fold: { open: false, toggle: vi.fn() } }), OWNER_ME, { drawer: true });
  expect(screen.getByRole("heading", { name: "Collaborate" }).querySelector("button")).toBeNull();
  expect(document.getElementById("chat-body")!.getAttribute("data-open")).toBe("true");
  expect(screen.queryByRole("separator")).toBeNull();
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  expect(document.getElementById("chat")!.style.height).toBe("");
  fireEvent.click(button("People in Queue jump: 4"));
  expect(button("Add people")).toBeTruthy();
});

function drawer(over: Partial<SharedChatState>) {
  const shared = stub(over);
  view(<ChatDrawer shared={shared} projects={PROJECTS} onProject={() => {}} />, GUEST_ME);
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
  const { container } = render(<ChatDrawer shared={stub()} projects={PROJECTS} onProject={() => {}} />);
  expect(container.innerHTML).toBe("");
});

const endDialog = () => document.querySelector("dialog[aria-labelledby='end-chat-title']") as HTMLDialogElement | null;

test("End chat asks first, naming the chat and all it deletes, and Cancel ends nothing", () => {
  const shared = stub();
  chat(shared);
  const end = button("End Queue jump");
  fireEvent.click(end);
  const dialog = endDialog()!;
  expect(dialog.open).toBe(true);
  expect(within(dialog).getByRole("heading").textContent).toBe("End Queue jump?");
  const effects = [...dialog.querySelectorAll("li")].map((l) => l.textContent);
  expect(effects).toEqual([
    "deletes every message in the chat",
    "stops the chat's Claude, so its next @Claude starts a new one that knows nothing of this chat",
    "removes every invite to the chat, so the people you invited can no longer read its projects",
  ]);
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(endDialog()).toBeNull();
  expect(calls("end_chat")).toEqual([]);
  expect(shared.reload).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(end);
});

test("confirming ends the open chat, reloads the chats and closes the dialog; Escape cannot close it while it ends", async () => {
  let finish = () => {};
  backend({ end_chat: () => new Promise<void>((r) => (finish = r)) });
  const shared = stub();
  chat(shared);
  fireEvent.click(button("End Queue jump"));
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
  expect(calls("end_chat")).toEqual([{ chat: 1 }]);
  expect(shared.reload).toHaveBeenCalledTimes(1);
  expect(endDialog()).toBeNull();
});

test("when ending fails, the dialog stays open and the chat shows why", async () => {
  backend({
    end_chat: () => {
      throw "database is locked";
    },
  });
  chat(stub());
  fireEvent.click(button("End Queue jump"));
  const dialog = endDialog()!;
  await act(async () => fireEvent.click(within(dialog).getByRole("button", { name: "End chat" })));
  expect(endDialog()!.open).toBe(true);
  expect((within(dialog).getByRole("button", { name: "End chat" }) as HTMLButtonElement).disabled).toBe(false);
  expect(screen.getByRole("alert").textContent).toBe("database is locked");
});

// Votes: the icon on question lines, the dialog that starts a vote, the popup that asks for one, and the result line.
const [, , , , DANIEL_ASKS, RESULT, PRIYA_ASKS] = FULL.messages;
const OPEN = FULL.votes[0];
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
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text, PRIYA_ASKS.text]);
  expect(startIcon()[0].title).toBe("Click to put this question to a vote");
});

test("a line with an open vote says until when instead of the icon; a Vote button only shows to who has not voted", () => {
  const { unmount } = chat(stub({ chat: FULL, reload: vi.fn() }));
  const open = lineOf(PRIYA_ASKS.text).querySelector(".chat-vote-open")!;
  expect(open.textContent).toBe(`Voting until ${hhmm(OPEN.ends_at)}`);
  expect(iconLines()).toEqual([ASKS_CLAUDE, DANIEL_ASKS.text]);
  unmount();
  chat(stub({ chat: chatWith(asked), reload: vi.fn() }), GUEST_ME);
  expect(within(lineOf(PRIYA_ASKS.text)).getByRole("button", { name: "Vote" })).toBeTruthy();
});

test("the vote icon opens a dialog with the question, two empty choices and five minutes; Cancel starts nothing", () => {
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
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
  chat(stub({ chat: { ...FULL, votes: [] }, reload: vi.fn() }));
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
  chat(stub({ chat: { ...FULL, votes: [] }, reload }));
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
  expect(calls("start_vote")).toEqual([{ chat: 1, messageId: DANIEL_ASKS.id, choices: ["Yes", "No"], minutes: 10 }]);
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
  expect(calls("cast_vote")).toEqual([{ chat: 1, voteId: OPEN.id, choice: "Slide" }]);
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
  chat(stub({ chat: chatWith(asked, second), reload: vi.fn() }), GUEST_ME);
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
  chat(stub({ chat: FULL, reload: vi.fn() }));
  const line = document.querySelector(".chat-vote")!;
  expect(line.querySelector(".chat-meta")!.textContent).toBe(`Will vote result · time ran out ${hhmm(RESULT.at)}`);
  expect(line.querySelector(".vote-question")!.textContent).toBe(RESULT.vote!.question);
  expect([...line.querySelectorAll(".vote-tallies li")].map((li) => li.textContent)).toEqual(["Yes2 votesWill, Priya", "No0 votes"]);
  expect([...line.querySelectorAll(".vote-bar-fill")].map((b) => (b as HTMLElement).style.width)).toEqual(["100%", "0%"]);
  expect(line.querySelector(".vote-missed")!.textContent).toBe("Did not vote: Daniel");
});

test("a result lists the choice with the most votes first, sized against the largest count, and keeps tied choices in order", () => {
  const tallies = [
    { choice: "No", voters: ["Daniel"] },
    { choice: "Maybe", voters: ["Ann"] },
    { choice: "Yes", voters: ["Will", "Priya"] },
  ];
  const sorted = { ...RESULT, id: 22, vote: { ...RESULT.vote!, tallies } };
  const none = { ...RESULT, id: 23, vote: { ...RESULT.vote!, tallies: [{ choice: "A", voters: [] }] } };
  chat(stub({ chat: { ...FULL, messages: [sorted, none], votes: [] }, reload: vi.fn() }));
  const [first, second] = document.querySelectorAll(".chat-vote");
  expect([...first.querySelectorAll(".vote-choice")].map((c) => c.textContent)).toEqual(["Yes", "No", "Maybe"]);
  expect([...first.querySelectorAll(".vote-bar-fill")].map((b) => (b as HTMLElement).style.width)).toEqual(["100%", "50%", "50%"]);
  expect(tallies.map((t) => t.choice)).toEqual(["No", "Maybe", "Yes"]);
  expect(second.querySelector(".vote-bar-fill")!.getAttribute("style")).toContain("width: 0%");
  expect(second.querySelector(".vote-voters")).toBeNull();
});

test("a result everyone voted in says so and names nobody missing; a result line with no result shows only its heading", () => {
  const everyone = { ...RESULT, id: 20, vote: { ...RESULT.vote!, timed_out: false, missed: [] } };
  const empty = { ...RESULT, id: 21, vote: null };
  chat(stub({ chat: { ...FULL, messages: [everyone, empty], votes: [] }, reload: vi.fn() }));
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
// The open chat with one message from the owner.
const saying = (text: string) => stub({ chat: { ...FULL, messages: [{ id: 1, chat_id: 1, author: "owner", name: "Will", text, at: "2026-12-01T09:00:00Z", kind: "message", vote: null }] } });

test("a pasted image is saved, blocks Send while it uploads, and is sent as its path, with no text needed", async () => {
  withObjectUrls();
  let save!: (path: string) => void;
  backend({ save_attachment: () => new Promise((r) => (save = r)) });
  chat(stub());
  pasteImage([png()]);
  await waitFor(() => expect(calls("save_attachment")).toEqual([new Uint8Array([1, 2, 3])]));
  expect(button("Uploading…").disabled).toBe(true);
  await act(async () => save(SAVED));
  expect(screen.getByText("Ready")).toBeTruthy();
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ chat: 1, text: SAVED }]));
  await waitFor(() => expect(screen.queryByText("Ready")).toBeNull());
});

test("a guest pastes an image and sends it after their text", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  chat(stub(), GUEST_ME);
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "look" } });
  pasteImage([png()]);
  await screen.findByText("Ready");
  fireEvent.click(button("Send"));
  await waitFor(() => expect(calls("post_chat")).toEqual([{ chat: 1, text: `look\n\n${SAVED}` }]));
});

test("an image the Mac refuses says why and is not sent", async () => {
  withObjectUrls();
  backend({ save_attachment: () => Promise.reject("This image is larger than 10 MB.") });
  chat(stub(), GUEST_ME);
  pasteImage([png()]);
  expect((await screen.findByRole("alert")).textContent).toBe("Not added: This image is larger than 10 MB.");
  expect(button("Send").disabled).toBe(true);
});

test("pasting text leaves it to the field, and nothing is saved", () => {
  chat(stub());
  pasteImage([new File(["hi"], "notes.txt", { type: "text/plain" })]);
  expect(calls("save_attachment")).toEqual([]);
});

test("an image dropped on the message box is added; any other file dropped is left to the browser", async () => {
  withObjectUrls();
  backend({ save_attachment: () => SAVED });
  chat(stub());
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
    const { unmount } = chat(saying(`T12 broke\n\n${SAVED}`), me);
    const image = (await screen.findByRole("img", { name: "Sent image" })) as HTMLImageElement;
    expect(image.src).toBe("data:image/png;base64,cat.png");
    expect(screen.getByRole("link", { name: "T12" })).toBeTruthy();
    expect(screen.queryByText(SAVED)).toBeNull();
    unmount();
  }
});

test("a message of images alone has no text block", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  chat(saying(SAVED));
  await screen.findByRole("img", { name: "Sent image" });
  expect(document.querySelector(".chat-text .md")).toBeNull();
});

test("the list scrolls to the bottom again once a message's image has loaded", async () => {
  backend({ read_attachment: () => "data:image/png;base64,x" });
  const scrollTo = vi.fn();
  HTMLElement.prototype.scrollTo = scrollTo;
  chat(saying(SAVED));
  const image = await screen.findByRole("img", { name: "Sent image" });
  scrollTo.mockClear();
  fireEvent.load(image);
  expect(scrollTo).toHaveBeenCalledTimes(1);
  delete (HTMLElement.prototype as Partial<HTMLElement>).scrollTo;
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
