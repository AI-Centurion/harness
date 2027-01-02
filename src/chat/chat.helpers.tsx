import { render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { afterEach, beforeEach, vi } from "vitest";
import { ChatDrawer, SharedChat, ShownPaneContext, type Chat, type ChatInfo, type ChatList, type SharedChatState, type OpenVote, type ShownPane } from "../chat";
import { inboxAnswers } from "../mock/inbox";
import { SLACK_THREADS } from "../mock/slack";
import { CHATS, GUEST_ME, OWNER_ME, PEOPLE, makeShared, sharedAnswers } from "../mock/shared";
import { MeContext, type Whoami } from "../sharing";
import { phoneLayout } from "../util";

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
export function backend(over: Record<string, Handler> = {}) {
  const handlers: Record<string, Handler> = { transcript_log: () => EMPTY_LOG, ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

export const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

export const INVITES = [
  { login: "daniel@adeptmind.ai", name: "Daniel", added_at: "2026-12-01 09:00:00" },
  { login: "priya@adeptmind.ai", name: "Priya", added_at: "2026-12-01 09:00:00" },
];

export const [QUEUE_JUMP, BILLING, SITE, WEEKLY] = CHATS.map((c) => c.info);

export const FULL: Chat = { chat: QUEUE_JUMP, messages: CHATS[0].messages, invites: INVITES, votes: CHATS[0].votes };

export const LIST: ChatList = { chats: [QUEUE_JUMP, BILLING, SITE], sharing: true };

export const PROJECTS = [
  { id: "harness", name: "Harness" },
  { id: "api", name: "Billing API" },
  { id: "site", name: "Site" },
];
export const SLACK_PROJECTS = PROJECTS.map((p) => ({ ...p, archived: false }));

export const NO_CLAUDE_NEWS = { asking: new Set<number>(), finished: new Set<number>(), waiting: new Set<number>(), anyWaiting: false };
const [MARIA] = inboxAnswers.inbox_conversations();

export const SHOWN: ShownPane = { kind: "log", key: "sid-x/tx", name: "Queue jump with Daniel", pane: "%3" };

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

export function view(ui: ReactNode, me: Whoami = OWNER_ME, shown: ShownPane | null = SHOWN) {
  return render(
    <MeContext.Provider value={me}>
      <ShownPaneContext.Provider value={[shown, () => {}]}>{ui}</ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
}

// The messaging conversations as useInbox gives them: none, with every action a mock.
export function inboxState(over: Partial<SharedChatState["inbox"]> = {}): SharedChatState["inbox"] {
  return {
    conversations: [],
    tabs: [],
    current: null,
    news: NO_CLAUDE_NEWS,
    messages: [],
    end: vi.fn(async () => {}),
    mute: vi.fn(async () => {}),
    open: vi.fn(async () => {}),
    bringIn: vi.fn(async () => {}),
    update: vi.fn(async () => MARIA),
    setProjects: vi.fn(async () => MARIA),
    nameContact: vi.fn(async () => null),
    refresh: vi.fn(),
    ...over,
  };
}

// The chats' state as useSharedChat gives it, with the open tab on Queue jump and every action a mock. Picking a Slack or
// comment tab goes to that kind's own pick.
export function stub(over: Partial<SharedChatState> = {}): SharedChatState {
  const state: SharedChatState = {
    list: LIST,
    current: QUEUE_JUMP,
    chat: FULL,
    pick: vi.fn(),
    rename: vi.fn(async () => null),
    reload: vi.fn(),
    fold: { open: true, toggle: vi.fn(), show: vi.fn() },
    slack: { threads: [], asking: new Set<number>(), finished: new Set<number>(), waiting: new Set<number>(), anyWaiting: false, current: null, messages: [], firstUnreadTs: null, pick: vi.fn(), end: vi.fn(async () => {}), muteSender: vi.fn(async () => {}), bringIn: vi.fn(async () => {}), update: vi.fn(async () => SLACK_THREADS[0]), setProjects: vi.fn(async () => SLACK_THREADS[0]), refresh: vi.fn() },
    comments: { threads: [], current: null, comments: [], firstUnreadId: null, pick: vi.fn(), end: vi.fn(async () => {}), reply: vi.fn(async () => {}), refresh: vi.fn() },
    pickSlack: (id) => state.slack.pick(id),
    pickComment: (id) => state.comments.pick(id),
    inbox: inboxState(),
    pickInbox: vi.fn(),
    openInbox: vi.fn(async () => {}),
    openSlack: vi.fn(),
    chatsOn: true,
    on: true,
    showing: true,
    open: false,
    setOpen: vi.fn(),
    back: false,
    unreadConversations: 0,
    unreadBy: {},
    seenAtOpen: 0,
    leave: vi.fn(),
    reopen: vi.fn(),
    focus: QUEUE_JUMP,
    ...over,
  };
  return state;
}

// The open tab's chat with nothing in it yet, its tab last when the list lacks it.
export const empty = (chat: ChatInfo = SITE) => stub({ list: { ...LIST, chats: [...LIST.chats.filter((c) => c.id !== chat.id), chat] }, current: chat, chat: { chat, messages: [], invites: [], votes: [] } });

export function chat(shared: SharedChatState, me: Whoami = OWNER_ME, more: { drawer?: boolean; selected?: string | null; onProject?: (id: string) => void; shown?: ShownPane | null } = {}) {
  const { shown = SHOWN, onProject = () => {}, ...rest } = more;
  return view(<SharedChat shared={shared} projects={PROJECTS} slackProjects={SLACK_PROJECTS} onProject={onProject} {...rest} />, me, shown);
}

export function asPhone(run: () => void) {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    run();
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
}

// The mock back end with the three chats, as `me` sees them.
export function live(me: Whoami = OWNER_ME, sharing = true) {
  const s = makeShared(me, PEOPLE, undefined, CHATS);
  s.sharing = sharing;
  backend(sharedAnswers(s));
  return s;
}

export const tab = (name: string) => screen.getByRole("tab", { name }) as HTMLButtonElement;

export const peopleDialog = () => document.querySelector("dialog[aria-labelledby='chat-people-title']") as HTMLDialogElement | null;

export const projectsDialog = () => document.querySelector("dialog[aria-labelledby='chat-projects-title']") as HTMLDialogElement | null;

export const contextDialog = () => document.querySelector("dialog[aria-labelledby='chat-context-title']") as HTMLDialogElement | null;

export const box = (name: string) => within(contextDialog()!).getByRole("checkbox", { name }) as HTMLInputElement;

// The header under the queue, with the chat `from` pixels high, and a mock pointer capture.
export function header(shared: SharedChatState, from = 300) {
  chat(shared);
  Object.defineProperty(document.getElementById("chat")!, "offsetHeight", { value: from, configurable: true });
  const head = document.querySelector(".chat-head") as HTMLElement;
  Object.assign(head, { setPointerCapture: vi.fn() });
  return head;
}

export function drawer(over: Partial<SharedChatState>) {
  const shared = stub(over);
  view(<ChatDrawer shared={shared} projects={PROJECTS} slackProjects={SLACK_PROJECTS} onProject={() => {}} />, GUEST_ME);
  return shared;
}

// Votes: the icon on question lines, the dialog that starts a vote, the popup that asks for one, and the result line.
export const [, , , , DANIEL_ASKS, RESULT, PRIYA_ASKS] = FULL.messages;

export const OPEN = FULL.votes[0];

export const lineOf = (text: string) => screen.getByText(text, { selector: ".chat-text *" }).closest("li")!;

export const voteDialog = () => document.querySelector("dialog[aria-labelledby='vote-title']") as HTMLDialogElement | null;

export const asked: OpenVote = { ...OPEN, voted: ["owner"] };

export const chatWith = (...open: OpenVote[]): Chat => ({ ...FULL, votes: open });

// The open chat with one message from the owner.
export const saying = (text: string) => stub({ chat: { ...FULL, messages: [{ id: 1, chat_id: 1, author: "owner", name: "Will", text, at: "2026-12-01T09:00:00Z", kind: "message", vote: null }] } });
