// The chats the owner runs with the people they invite (src-tauri/src/chat.rs, commands/shared.rs). Each chat is about
// the projects in its context, and has its own Claude, which reads only those projects (tools/chat.rs); the people
// invited to it read only those projects too (guest.rs). Under the queue on a desktop, and a drawer on the phone or
// where no queue shows; the phone's top bar opens it.
import { createContext, type FormEvent, type MouseEvent, type PointerEvent, type ReactNode, type RefObject, useContext, useEffect, useRef, useState } from "react";
import { ResizeHandle } from "./app/ResizeHandle";
import { ChatContextDialog, InviteDialog } from "./dialogs";
import { MicButton, useDictation } from "./dictation";
import { ContextIcon, PersonIcon, PlusIcon, TalkIcon, VoteIcon } from "./icons";
import { AddImageButton, ImageField, useImages, withImages } from "./images";
import { AttachmentImage, Markdown, splitImages } from "./markdown";
import { isReadOnly, useMe, type Whoami } from "./sharing";
import { invoke, poll } from "./transport";
import { Fold } from "./queue";
import { NameField } from "./project";
import { QUEUE_LINK, useDialogButton, usePhone, useRefocus, type View } from "./util";

// What the main pane can show (useShowPane): Send to Claude types into the pane of a conversation's agent.
export type PaneKind = "log" | "assistant" | "brief" | "archived" | "pr" | "branch-diff" | "file" | "artifact" | "metrics";
// What a chat's Claude last showed everyone in the chat (tools/chat.rs `set_view`): a project's page or metrics by its
// id, a queue item or archived item by its number, or a pull request as its repository folder, `#`, and its number.
export type ChatView = { kind: "project" | "brief" | "archived" | "pr" | "metrics"; key: string };
// A chat line by its id and author, for counting the unread ones.
export type Recent = { id: number; author: string };
// `view_seq` counts the views shown, so each window follows a new one once. `all`: the chat is about every project in
// Harness, including ones added later, and `projects` is empty. `recent`: its newest lines, oldest first
// (db/shared.rs RECENT_LIMIT).
export type ChatInfo = { id: number; title: string; created_at: string; all: boolean; projects: string[]; view: ChatView | null; view_seq: number; recent: Recent[] };
// `sharing`: the owner has not switched sharing off in Settings.
export type ChatList = { chats: ChatInfo[]; sharing: boolean };
export type ChatMessage = {
  id: number;
  chat_id: number;
  // A Tailscale login, `owner` or `claude`.
  author: string;
  name: string;
  text: string;
  at: string;
  kind: "message" | "claude" | "added" | "vote";
  // The result a `vote` line shows.
  vote: VoteResult | null;
};
// A question put to a vote and not yet closed: `message_id` is its chat line, `name` who started it, and `voted` the
// logins of those who have voted.
export type OpenVote = { id: number; message_id: number; question: string; choices: string[]; name: string; ends_at: string; voted: string[] };
// How a vote ended: each choice with the names of those who chose it and, when the time ran out first, who did not vote.
export type VoteResult = { question: string; timed_out: boolean; tallies: { choice: string; voters: string[] }[]; missed: string[] };
export type Invite = { login: string; name: string; added_at: string };
export type Chat = { chat: ChatInfo; messages: ChatMessage[]; invites: Invite[]; votes: OpenVote[] };
// A project as the chat names it.
export type ChatProject = { id: string; name: string };

export const NO_CHATS: ChatList = { chats: [], sharing: false };
export const CHAT_POLL_MS = 3000;
// The chat tab last picked.
const TAB_KEY = "chatTab";
// What each chat last showed, by chat id: ChatShown.
const SHOWN_KEY = "chatShown";

// What the main pane showed while a chat was open: its project, the view in it, and the queue item open in it, as the
// brief (`showBrief`) or its worker. A switch back to the chat shows it again.
export type ChatShown = { project: string; view: View | null; brief: number | null; showBrief: boolean };

function readShown(): Record<string, ChatShown> {
  try {
    const all: unknown = JSON.parse(localStorage.getItem(SHOWN_KEY) ?? "{}");
    return all && typeof all === "object" ? (all as Record<string, ChatShown>) : {};
  } catch {
    return {};
  }
}
// What chat `id` last showed, if anything.
export function chatShownIn(id: number): ChatShown | null {
  const shown = readShown()[id];
  return typeof shown?.project === "string" ? shown : null;
}
// Records what chat `id` shows, dropping the records of chats no longer in `chats`.
export function rememberChatShown(id: number, shown: ChatShown, chats: ChatInfo[]) {
  const kept = Object.fromEntries(Object.entries(readShown()).filter(([k]) => chats.some((c) => String(c.id) === k)));
  try {
    localStorage.setItem(SHOWN_KEY, JSON.stringify({ ...kept, [id]: shown }));
  } catch {}
}

// `cmd`'s answer, read at once, every 3 seconds and on each new `tick`; null while `args` is null. A failed read keeps
// the last answer. `set` changes it until the next read.
function usePolled<T>(cmd: string, args: Record<string, unknown> | null, tick: number) {
  const [value, setValue] = useState<T | null>(null);
  const key = args && JSON.stringify(args);
  useEffect(() => {
    if (key === null) return;
    let live = true;
    const load = () => poll<T>(cmd, JSON.parse(key)).then((v) => live && setValue(v), () => {});
    load();
    const timer = setInterval(load, CHAT_POLL_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [cmd, key, tick]);
  return { value: key === null ? null : value, set: setValue };
}

// The chats, the one whose tab is picked (else the first), and its messages. `rename` renames a chat and shows its new
// name at once; it resolves to null, or the error to show.
export function useChats() {
  const [tick, setTick] = useState(0);
  const polled = usePolled<ChatList>("list_chats", {}, tick);
  const list = polled.value ?? NO_CHATS;
  const [picked, setPicked] = useState(() => Number(localStorage.getItem(TAB_KEY)) || 0);
  const current = list.chats.find((c) => c.id === picked) ?? list.chats.at(0) ?? null;
  const read = usePolled<Chat>("chat_messages", current && { chat: current.id }, tick).value;
  const pick = (id: number) => {
    localStorage.setItem(TAB_KEY, String(id));
    setPicked(id);
  };
  async function rename(id: number, title: string) {
    try {
      const renamed = await invoke<ChatInfo>("rename_chat", { chat: id, title });
      polled.set((l) => l && { ...l, chats: l.chats.map((c) => (c.id === id ? renamed : c)) });
      return null;
    } catch (e) {
      return String(e);
    }
  }
  // A read of another tab's chat, still showing just after a switch, is not this one's.
  const chat = read?.chat.id === current?.id ? read : null;
  return { list, current, chat, pick, rename, reload: () => setTick((t) => t + 1) };
}

// A guest always has the chats; the owner has them unless they switched sharing off in Settings.
export const chatShown = (me: Whoami, list: ChatList) => isReadOnly(me) || list.sharing;

// Each new view `chat`'s Claude shows, sent to App (useNotificationTargets) once: not the one it had when first read.
export const CHAT_VIEW_EVENT = "harness-chat-view";
export const followView = (view: ChatView) => dispatchEvent(new CustomEvent(CHAT_VIEW_EVENT, { detail: view }));

export function useFollowView(chat: ChatInfo | null) {
  const seen = useRef(new Map<number, number>());
  useEffect(() => {
    if (!chat) return;
    const last = seen.current.get(chat.id);
    seen.current.set(chat.id, chat.view_seq);
    if (last !== undefined && chat.view_seq > last && chat.view) followView(chat.view);
  }, [chat?.id, chat?.view_seq]);
}

// What the main pane shows: `key` names it to the back end (panes.rs), `name` to people, and `pane` is the tmux pane
// of a conversation's agent, which Send to Claude types into.
export type ShownPane = { kind: PaneKind; key: string; name: string; pane: string | null };
export const ShownPaneContext = createContext<[ShownPane | null, (shown: ShownPane | null) => void]>([null, () => {}]);
export const useShownPane = () => useContext(ShownPaneContext)[0];

// Tells the chat that `shown` is shown, until it is not.
export function useShowPane(shown: ShownPane | null) {
  const set = useContext(ShownPaneContext)[1];
  const key = shown && JSON.stringify(shown);
  useEffect(() => {
    if (!key) return;
    set(JSON.parse(key) as ShownPane);
    return () => set(null);
  }, [key]);
}

// The key of a conversation's log: its session, and its transcript where that differs (panes.rs log_key).
export const logKey = (sessionId: string, transcript: string) => (sessionId === transcript ? sessionId : `${sessionId}/${transcript}`);

const ownerName = (me: Whoami) => me.owner || (isReadOnly(me) ? "" : me.name) || "Owner";

// The colour a person's name and chip dot take: the owner's, Claude's, or one of four for the people invited.
export function tone(author: string, invites: Invite[]) {
  if (author === "owner" || author === "claude") return author;
  const n = invites.findIndex((i) => i.login === author);
  return n < 0 ? "guest" : `guest-${n % 4}`;
}

export type ChatPerson = { login: string; name: string; note: string; tone: string };

// Everyone in the chat but Claude: the owner, then the people invited.
export function chatPeople(me: Whoami, invites: Invite[]): ChatPerson[] {
  const host = { login: "owner", name: ownerName(me), note: "host", tone: "owner" };
  const guests = invites.map((i) => ({ login: i.login, name: i.name, note: "", tone: tone(i.login, invites) }));
  return [host, ...guests];
}

// "Message Daniel and Priya · @Claude to ask Claude", naming everyone else in the chat.
export function placeholder(me: Whoami, people: ChatPerson[]) {
  const others = people.filter((p) => p.login !== me.login).map((p) => p.name);
  const names = others.length > 1 ? `${others.slice(0, -1).join(", ")} and ${others[others.length - 1]}` : others[0] ?? "the chat";
  return `Message ${names} · @Claude to ask Claude`;
}

// The local time of an ISO timestamp, as 10:48; empty when it is not one.
export function hhmm(iso: string) {
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return Number.isNaN(d.getTime()) ? "" : `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

// Whether a chat line asks something: its text, less any code, ends with a question mark.
export const looksLikeQuestion = (text: string) => text.replace(/```[\s\S]*?```|`[^`\n]*`/g, "").trim().endsWith("?");

// "1 vote", "2 votes".
export const votes = (n: number) => `${n} ${n === 1 ? "vote" : "votes"}`;

// The most choices a vote offers and its longest time limit in minutes (db/shared.rs MAX_CHOICES, MAX_VOTE_MINUTES).
const MAX_CHOICES = 10;
const MAX_VOTE_MINUTES = 24 * 60;

// A question line's Vote button asks VotePopup to show that vote again after Not now.
export const VOTE_EVENT = "harness-vote";
const showVote = (id: number) => dispatchEvent(new CustomEvent(VOTE_EVENT, { detail: id }));

// `text` with each queue item number (T103) outside code made a link to the item.
export function withQueueLinks(text: string) {
  return text
    .split(/(```[\s\S]*?```|`[^`\n]*`)/)
    .map((part, i) => (i % 2 ? part : part.replace(/(?<![\w[/])T(\d+)(?![\w\]])/g, `[T$1](${QUEUE_LINK}$1)`)))
    .join("");
}

// The names of a chat's projects, in its order; a project this window cannot see is left out.
export const contextProjects = (chat: ChatInfo, projects: ChatProject[]) => chat.projects.flatMap((id) => projects.filter((p) => p.id === id));

const SEEN_KEY = "chatSeen";
const seenKey = (id: number) => `${SEEN_KEY}:${id}`;

// The lines others posted in each chat since it was last open, by chat id, and their total. `openId`: the chat shown
// now, whose lines are seen as they come, so it has none.
export function useChatUnread(chats: ChatInfo[], me: Whoami, openId: number | null) {
  const [seen, setSeen] = useState<Record<number, number>>({});
  const seenIn = (id: number) => seen[id] ?? (Number(localStorage.getItem(seenKey(id))) || 0);
  const open = chats.find((c) => c.id === openId);
  const last = open?.recent.at(-1)?.id ?? 0;
  const openSeen = open ? seenIn(open.id) : 0;
  useEffect(() => {
    if (!open || last <= openSeen) return;
    localStorage.setItem(seenKey(open.id), String(last));
    setSeen((s) => ({ ...s, [open.id]: last }));
  }, [open?.id, last, openSeen]);
  const byChat: Record<number, number> = {};
  for (const c of chats) byChat[c.id] = c.id === openId ? 0 : c.recent.filter((m) => m.id > seenIn(c.id) && m.author !== me.login).length;
  const total = Object.values(byChat).reduce((a, b) => a + b, 0);
  return { byChat, total };
}

// "Collaborate", or "Collaborate, 3 unread".
const collaborateLabel = (unread: number) => (unread ? `Collaborate, ${unread} unread` : "Collaborate");

// The red count of unread lines.
const UnreadCount = ({ n }: { n: number }) => (n > 0 ? <span className="chat-unread">{n}</span> : null);

// The phone's top-bar button that opens the chat drawer, with the number of unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" aria-label={collaborateLabel(unread)} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      <UnreadCount n={unread} />
    </button>
  );
}

const MIN_HEIGHT = 120;
const OPEN_KEY = "chatOpen";

// Whether the chat under the queue is open (kept in localStorage, open until minimised).
function useChatOpen() {
  const [open, setOpen] = useState(() => localStorage.getItem(OPEN_KEY) !== "0");
  const toggle = () => {
    localStorage.setItem(OPEN_KEY, open ? "0" : "1");
    setOpen(!open);
  };
  return { open, toggle };
}

// The chat's height under the queue, dragged by its top edge or its header and kept; null for half the column.
function useChatHeight() {
  const key = "chatHeight";
  const [height, setHeight] = useState<number | null>(() => Number(localStorage.getItem(key)) || null);
  const save = () => height && localStorage.setItem(key, String(height));
  return { height, setHeight, save };
}

// How far the pointer moves on the header before a press is a drag and not a click.
const DRAG_PX = 4;

// The header under the queue as the chat's toggle and its grip: a press that moves less than DRAG_PX toggles the chat
// on its click; one that moves further resizes it, opening it when dragged up while folded, and does not toggle.
function useHeadGrip(box: RefObject<HTMLElement | null>, fold: { open: boolean; toggle: () => void }, setHeight: (h: number) => void, save: () => void) {
  const drag = useRef<{ y: number; from: number; moving: boolean } | null>(null);
  const dragged = useRef(false);
  const clamp = (h: number) => Math.min(Math.max(h, MIN_HEIGHT), innerHeight - MIN_HEIGHT);
  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || (e.target as Element).closest(".chat-new")) return;
    dragged.current = false;
    drag.current = { y: e.clientY, from: box.current!.offsetHeight, moving: false };
    // Captured from the press, as the first move off a folded header's few pixels would otherwise go elsewhere.
    e.currentTarget.setPointerCapture?.(e.pointerId);
  }
  function onPointerMove(e: PointerEvent) {
    const press = drag.current;
    if (!press) return;
    const up = press.y - e.clientY;
    if (!press.moving && Math.abs(up) < DRAG_PX) return;
    if (!press.moving) {
      press.moving = true;
      document.body.classList.add("resizing");
    }
    if (!fold.open && up > 0) fold.toggle();
    if (fold.open || up > 0) setHeight(clamp(press.from + up));
  }
  function onPointerUp() {
    if (drag.current?.moving) {
      document.body.classList.remove("resizing");
      dragged.current = true;
      save();
    }
    drag.current = null;
  }
  function onClick() {
    if (dragged.current) dragged.current = false;
    else fold.toggle();
  }
  return { onPointerDown, onPointerMove, onPointerUp, onPointerCancel: onPointerUp, onClick };
}

// Where a link in the chat leads: `queue` for an item, `pane` for a project opened from the chat's context.
export type ChatLeave = "queue" | "pane";

// The chats' state for App: the chats, the open tab's chat, whether they show, the drawer, the unread counts (per chat
// in `unreadBy`, and their total in `unread`), the Back to chat button that a link followed out of the drawer leaves,
// `showing`: the chat is open and not minimised, and `focus`: the open tab's chat while it shows, whose projects alone
// the sidebar lists; never an All chat, which has every project. `embedded`: the chat shows under the queue.
export function useSharedChat(me: Whoami, embedded: boolean, openQueue: () => void, closeQueue: () => void) {
  const chats = useChats();
  const fold = useChatOpen();
  const [open, setOpen] = useState(false);
  const [back, setBack] = useState(false);
  const on = chatShown(me, chats.list);
  const showing = embedded ? fold.open : open;
  const { byChat: unreadBy, total: unread } = useChatUnread(chats.list.chats, me, showing ? (chats.current?.id ?? null) : null);
  useFollowView(on ? chats.current : null);
  const leave = (to: ChatLeave) => {
    setOpen(false);
    setBack(true);
    if (to === "queue") openQueue();
  };
  const reopen = () => {
    setBack(false);
    closeQueue();
    setOpen(true);
  };
  const focus = on && showing && !chats.current?.all ? chats.current : null;
  return { ...chats, fold, on, showing, open, setOpen, back, unread, unreadBy, leave, reopen, focus };
}

export type SharedChatState = ReturnType<typeof useSharedChat>;

// `drawer`: a drawer from the right, not under the queue. `projects`: the projects this window knows, to name a chat's
// context and pick a new one. `selected`: the project shown, the context a new chat starts with. `onProject` opens a
// project named in the context.
export function SharedChat({ shared, projects, selected = null, drawer = false, onProject }: { shared: SharedChatState; projects: ChatProject[]; selected?: string | null; drawer?: boolean; onProject: (id: string) => void }) {
  const me = useMe();
  const phone = usePhone();
  const owner = !isReadOnly(me);
  const shown = useShownPane();
  const { current, chat, reload } = shared;
  const invites = chat?.invites ?? [];
  const people = chatPeople(me, invites);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The people dialog: the list of who is in the chat, or the invite dialog opened from it.
  const [peopleDialog, setPeopleDialog] = useState<"list" | "invite" | null>(null);
  // A guest's list of the open chat's projects.
  const [listing, setListing] = useState(false);
  // The context dialog: `new` to start a chat, `edit` to change the open one's projects.
  const [choosing, setChoosing] = useState<"new" | "edit" | null>(null);
  const [voting, setVoting] = useState<ChatMessage | null>(null);
  const ending = useDialogButton();
  const { height, setHeight, save } = useChatHeight();
  const open = drawer || shared.fold.open;
  const box = useRef<HTMLElement>(null);
  const grip = useHeadGrip(box, shared.fold, setHeight, save);
  const list = useRef<HTMLOListElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const dictation = useDictation(field, text, setText, setError);
  // Not kept with the project, as the text is not: a guest would read the owner's.
  const pictures = useImages(field);
  const messages = chat?.messages ?? [];
  const count = messages.length;
  const toBottom = () => void list.current?.scrollTo?.(0, list.current.scrollHeight);
  useEffect(toBottom, [count]);
  const hint = emptyHint(current, owner, phone, invites.length > 0 || count > 0);

  async function run(call: () => Promise<unknown>) {
    setBusy(true);
    try {
      await call();
      setError(null);
      reload();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  const end = () => run(() => invoke("end_chat", { chat: current!.id }));
  const uninvite = (login: string) => run(() => invoke("remove_invite", { chat: current!.id, login }));
  const forward = (m: ChatMessage) => shown?.pane && run(() => invoke("send_chat_to_claude", { id: m.id, pane: shown.pane }));
  async function send(e: FormEvent) {
    e.preventDefault();
    dictation.cancel();
    if (await run(() => invoke("post_chat", { chat: current!.id, text: withImages(text, pictures.images) }))) {
      setText("");
      pictures.clear();
    }
  }
  function leave(e: MouseEvent) {
    if ((e.target as Element).closest("a")?.getAttribute("href")?.startsWith(QUEUE_LINK)) shared.leave("queue");
  }
  function openProject(id: string) {
    onProject(id);
    if (drawer) shared.leave("pane");
  }
  function started(c: ChatInfo) {
    shared.pick(c.id);
    reload();
  }

  return (
    <section ref={box} id="chat" className={drawer ? "chat drawer" : "chat"} data-open={open} aria-label="Collaborate" style={height && !drawer && open ? { height } : undefined}>
      {!drawer && open && <ResizeHandle label="Collaborate height" side="bottom" value={height ?? box.current?.offsetHeight ?? 0} min={MIN_HEIGHT} max={innerHeight - MIN_HEIGHT} set={setHeight} done={save} />}
      <header className="chat-head" {...(drawer ? {} : grip)}>
        <h2>
          {drawer ? (
            "Collaborate"
          ) : (
            <button aria-expanded={open} aria-controls="chat-body" aria-label={open ? "Collaborate" : collaborateLabel(shared.unread)}>
              Collaborate
              {!open && <UnreadCount n={shared.unread} />}
            </button>
          )}
        </h2>
        {open && owner && (
          <button className="chat-new" onClick={(e) => (e.stopPropagation(), setChoosing("new"))}>
            <PlusIcon /> New chat
          </button>
        )}
      </header>
      <Fold open={open} id="chat-body">
        <ChatTabs chats={shared.list.chats} current={current} unread={shared.unreadBy} onPick={shared.pick} onRename={owner ? shared.rename : undefined}>
          {current && (
            <>
              <PeopleButton chat={current} count={people.length + 1} onClick={() => setPeopleDialog("list")} />
              <ContextButton chat={current} named={contextProjects(current, projects)} onClick={owner ? () => setChoosing("edit") : () => setListing(true)} />
              {owner && (
                <button ref={ending.button} className="chat-tab-icon chat-end" aria-label={`End ${current.title}`} title="End chat" disabled={busy} onClick={ending.show}>
                  ×
                </button>
              )}
            </>
          )}
        </ChatTabs>
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        {hint && <p className="chat-empty muted">{hint}</p>}
        {/* Again once a message's image has loaded, as it makes the list taller. */}
        <ol className="chat-messages" ref={list} onClickCapture={leave} onLoadCapture={toBottom}>
          {messages.map((m) => (
            <ChatLine
              key={m.id}
              m={m}
              tone={tone(m.author, invites)}
              owner={owner}
              ownerName={ownerName(me)}
              shown={shown}
              busy={busy}
              vote={chat?.votes.find((v) => v.message_id === m.id)}
              login={me.login}
              onForward={() => forward(m)}
              onStartVote={() => setVoting(m)}
            />
          ))}
        </ol>
        {current && (
          <form className="chat-send" onSubmit={send} onDragOver={(e) => e.preventDefault()} onDrop={pictures.onDrop}>
            <ImageField state={pictures} disabled={busy} />
            <AddImageButton state={pictures} disabled={busy} />
            <MicButton dictation={dictation} disabled={busy} />
            <input ref={field} aria-label="Message" placeholder={placeholder(me, people)} value={text} onChange={(e) => (dictation.cancel(), setText(e.target.value))} onPaste={pictures.onPaste} />
            <button disabled={busy || (!text.trim() && !pictures.ready) || pictures.uploading}>{pictures.uploading ? "Uploading…" : "Send"}</button>
          </form>
        )}
      </Fold>
      {peopleDialog === "list" && current && (
        <PeopleDialog
          title={current.title}
          people={people}
          canInvite={owner && !phone && (current.all || current.projects.length > 0)}
          onRemove={owner ? uninvite : undefined}
          onInvite={() => setPeopleDialog("invite")}
          onClose={() => setPeopleDialog(null)}
        />
      )}
      {peopleDialog === "invite" && current && <InviteDialog chat={current} onClose={() => (setPeopleDialog("list"), reload())} />}
      {listing && current && <ChatProjectsDialog chat={current} named={current.all ? projects : contextProjects(current, projects)} onProject={openProject} onClose={() => setListing(false)} />}
      {choosing && (
        <ChatContextDialog
          chat={choosing === "edit" ? current : null}
          projects={projects}
          start={choosing === "edit" ? current!.projects : selected ? [selected] : []}
          startAll={choosing === "edit" ? current!.all : true}
          onDone={started}
          onClose={() => setChoosing(null)}
        />
      )}
      {ending.open && current && <EndChatDialog title={current.title} onEnd={end} onClose={ending.close} />}
      {voting && <StartVoteDialog m={voting} onStarted={reload} onClose={() => setVoting(null)} />}
      {!drawer && <VotePopup chat={chat} reload={reload} />}
    </section>
  );
}

// What an empty chat says: that there is no chat yet, or, to the owner, the next step to share this one.
function emptyHint(current: ChatInfo | null, owner: boolean, phone: boolean, started: boolean) {
  if (!current) return owner ? "No chats yet. Start one with New chat, about the projects you pick." : "You are not in any chat.";
  if (!owner) return null;
  if (!current.all && !current.projects.length) return "Add a project to the chat to invite people to it. They read only the projects in it.";
  if (started) return null;
  return phone ? "Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac." : "Nobody is invited yet. Add people on your Tailscale network with the person button on this chat's tab; they read this chat's projects and chat here.";
}

type RenameChat = (id: number, title: string) => Promise<string | null>;

// A tab for each chat, with a red dot on one with unread lines; the open tab carries `children`, its controls, beside
// the tab button so a click on one does not pick the tab. With `onRename` (the owner's), a double click or F2 turns a
// tab into a field that renames it.
function ChatTabs({ chats, current, unread, onPick, onRename, children }: { chats: ChatInfo[]; current: ChatInfo | null; unread: Record<number, number>; onPick: (id: number) => void; onRename?: RenameChat; children: ReactNode }) {
  return (
    <div className="chat-tabs" role="tablist" aria-label="Chats">
      {chats.map((c) => {
        const picked = c.id === current?.id;
        return (
          <ChatTab key={c.id} chat={c} selected={picked} unread={unread[c.id] ?? 0} onPick={() => onPick(c.id)} onRename={onRename}>
            {picked && children}
          </ChatTab>
        );
      })}
    </div>
  );
}

function ChatTab({ chat, selected, unread, onPick, onRename, children }: { chat: ChatInfo; selected: boolean; unread: number; onPick: () => void; onRename?: RenameChat; children: ReactNode }) {
  const [renaming, setRenaming] = useState(false);
  const tabFocus = useRefocus();
  const startRenaming = onRename && (() => setRenaming(true));

  function stopRenaming() {
    tabFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <NameField
        id={`rename-chat-${chat.id}`}
        label="Chat name"
        initial={chat.title}
        onSubmit={async (title) => {
          // The field opens only with onRename.
          const err = await onRename!(chat.id, title);
          if (!err) stopRenaming();
          return err;
        }}
        onCancel={stopRenaming}
      />
    );
  return (
    <div className="chat-tab" data-selected={selected}>
      <button
        ref={tabFocus.ref}
        role="tab"
        aria-selected={selected}
        className="chat-tab-pick"
        onClick={onPick}
        onDoubleClick={startRenaming}
        onKeyDown={(e) => {
          if (e.key === "F2" && startRenaming) {
            e.preventDefault();
            startRenaming();
          }
        }}
      >
        <TalkIcon />
        <span>{chat.title}</span>
        {unread > 0 && <span className="chat-tab-dot" role="img" aria-label={`${unread} unread`} />}
      </button>
      {children}
    </div>
  );
}

// The open tab's people button: the person and how many are in the chat, Claude counted.
function PeopleButton({ chat, count, onClick }: { chat: ChatInfo; count: number; onClick: () => void }) {
  return (
    <button className="chat-tab-icon" aria-label={`People in ${chat.title}: ${count}`} title="People in the chat" onClick={onClick}>
      <PersonIcon />
      {count}
    </button>
  );
}

// "All projects", or the projects' names joined with commas, or "no projects".
const contextNames = (chat: ChatInfo, named: ChatProject[]) => (chat.all ? "All projects" : named.map((p) => p.name).join(", ") || "no projects");

// The open tab's context button: the book and "All" or the number of projects, naming them on hover.
function ContextButton({ chat, named, onClick }: { chat: ChatInfo; named: ChatProject[]; onClick: () => void }) {
  const label = `Chat context: ${contextNames(chat, named)}`;
  return (
    <button className="chat-tab-icon" aria-label={label} title={label} onClick={onClick}>
      <ContextIcon />
      {chat.all ? "All" : named.length}
    </button>
  );
}

// The people by name, then Claude last.
function badgeOrder(people: ChatPerson[]): ChatPerson[] {
  const byName = [...people].sort((x, y) => x.name.localeCompare(y.name));
  return [...byName, { login: "claude", name: "Claude", note: "the chat's Claude", tone: "claude" }];
}

// Who is in the chat, and Claude, as badges. For the owner, an × in the badge of each person invited and, when `canInvite`, Add
// people, which opens the invite dialog.
function PeopleDialog({ title, people, canInvite, onRemove, onInvite, onClose }: { title: string; people: ChatPerson[]; canInvite: boolean; onRemove?: (login: string) => void; onInvite: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const done = useRef<HTMLButtonElement>(null);
  // Done has the focus, not the first Remove, which Enter would otherwise press.
  useEffect(() => {
    dialog.current?.showModal();
    done.current?.focus();
  }, []);
  return (
    <dialog ref={dialog} className="connect chat-people-dialog" aria-labelledby="chat-people-title" onClose={onClose}>
      <h2 id="chat-people-title">People in {title}</h2>
      <ul className="chat-people-badges">
        {badgeOrder(people).map((p) => (
          <li key={p.login}>
            <span className={`chat-chip tone-${p.tone}`} title={p.note || undefined}>
              {p.name}
              {onRemove && p.tone.startsWith("guest") && (
                <button type="button" className="chat-chip-remove" aria-label={`Remove ${p.name}`} onClick={() => onRemove(p.login)}>
                  ×
                </button>
              )}
            </span>
          </li>
        ))}
      </ul>
      <div className="settings-row settings-actions">
        {canInvite && (
          <button type="button" className="close" onClick={onInvite}>
            <PlusIcon /> Add people
          </button>
        )}
        <button ref={done} type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}

// A guest's list of the chat's projects, each opening it in the main pane.
function ChatProjectsDialog({ chat, named, onProject, onClose }: { chat: ChatInfo; named: ChatProject[]; onProject: (id: string) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const open = (id: string) => {
    dialog.current?.close();
    onProject(id);
  };
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="chat-projects-title" onClose={onClose}>
      <h2 id="chat-projects-title">Projects in {chat.title}</h2>
      {named.length ? (
        <ul className="list">
          {named.map((p) => (
            <li key={p.id}>
              <button type="button" className="chat-project" onClick={() => open(p.id)}>
                {p.name}
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">This chat has no projects yet.</p>
      )}
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}

// Confirms ending the chat, saying everything it deletes first. Cancel comes first, so Enter on opening does not end it.
// `onEnd` answers whether it ended; when it did not, the chat shows the error and the dialog stays.
function EndChatDialog({ title, onEnd, onClose }: { title: string; onEnd: () => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [ending, setEnding] = useState(false);
  useEffect(() => dialog.current?.showModal(), []);
  async function confirm() {
    setEnding(true);
    if (await onEnd()) dialog.current?.close();
    else setEnding(false);
  }
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="end-chat-title" onClose={onClose} onCancel={(e) => ending && e.preventDefault()}>
      <h2 id="end-chat-title">End {title}?</h2>
      <p>Ending the chat cannot be undone. It:</p>
      <ul className="end-chat-effects">
        <li>deletes every message in the chat</li>
        <li>stops the chat's Claude, so its next @Claude starts a new one that knows nothing of this chat</li>
        <li>removes every invite to the chat, so the people you invited can no longer read its projects</li>
      </ul>
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={ending} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" disabled={ending} data-primary data-danger onClick={confirm}>
          {ending ? "Ending…" : "End chat"}
        </button>
      </div>
    </dialog>
  );
}

// A dialog's call to the back end: while it runs `busy`; when it works, `done` and the dialog closes; when it fails,
// the dialog stays open with the `error`.
function useDialogCall(dialog: RefObject<HTMLDialogElement | null>, done: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function call(cmd: string, args: Record<string, unknown>) {
    setBusy(true);
    try {
      await invoke(cmd, args);
      done();
      dialog.current?.close();
    } catch (err) {
      setError(String(err));
      setBusy(false);
    }
  }
  return { busy, error, call };
}

// The question put to a vote, its choices, which start as two empty rows, and the time limit. It stays open with the
// error when the vote cannot start.
function StartVoteDialog({ m, onStarted, onClose }: { m: ChatMessage; onStarted: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [choices, setChoices] = useState(["", ""]);
  const [minutes, setMinutes] = useState("5");
  const { busy, error, call } = useDialogCall(dialog, onStarted);
  useEffect(() => dialog.current?.showModal(), []);
  const ready = choices.every((c) => c.trim()) && Number(minutes) >= 1;
  function start(e: FormEvent) {
    e.preventDefault();
    call("start_vote", { chat: m.chat_id, messageId: m.id, choices, minutes: Number(minutes) });
  }
  return (
    <dialog ref={dialog} className="connect vote-start" aria-labelledby="vote-start-title" onClose={onClose}>
      <form onSubmit={start}>
        <h2 id="vote-start-title">Put this question to a vote</h2>
        <p className="vote-question">{m.text}</p>
        <fieldset className="vote-choices">
          <legend>Choices</legend>
          {choices.map((c, i) => (
            <div key={i} className="vote-choice-row">
              <input aria-label={`Choice ${i + 1}`} value={c} onChange={(e) => setChoices(choices.map((old, j) => (j === i ? e.target.value : old)))} />
              <button type="button" aria-label={`Remove choice ${i + 1}`} disabled={choices.length <= 2} onClick={() => setChoices(choices.filter((_, j) => j !== i))}>
                ×
              </button>
            </div>
          ))}
          <button type="button" className="vote-add" disabled={choices.length >= MAX_CHOICES} onClick={() => setChoices([...choices, ""])}>
            Add a choice
          </button>
        </fieldset>
        <label className="vote-minutes">
          Time limit
          <input type="number" min={1} max={MAX_VOTE_MINUTES} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
          minutes
        </label>
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        <div className="settings-row settings-actions">
          <button type="button" className="close" onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button className="close" data-primary disabled={busy || !ready}>
            {busy ? "Starting…" : "Start vote"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

// Asks this window's person to vote, one open vote at a time, in each of the open tab's chat's votes they have not voted in. Not now, or Escape, puts
// a vote aside until its line's Vote button is pressed (VOTE_EVENT).
export function VotePopup({ chat, reload }: { chat: Chat | null; reload: () => void }) {
  const me = useMe();
  const [aside, setAside] = useState<number[]>([]);
  useEffect(() => {
    const show = (e: Event) => setAside((ids) => ids.filter((id) => id !== (e as CustomEvent<number>).detail));
    addEventListener(VOTE_EVENT, show);
    return () => removeEventListener(VOTE_EVENT, show);
  }, []);
  const vote = chat?.votes.find((v) => !v.voted.includes(me.login) && !aside.includes(v.id));
  return chat && vote ? <VoteDialog key={vote.id} chat={chat.chat.id} vote={vote} onVoted={reload} onClose={() => setAside((ids) => [...ids, vote.id])} /> : null;
}

function VoteDialog({ chat, vote, onVoted, onClose }: { chat: number; vote: OpenVote; onVoted: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { busy, error, call } = useDialogCall(dialog, onVoted);
  useEffect(() => dialog.current?.showModal(), []);
  const cast = (choice: string) => call("cast_vote", { chat, voteId: vote.id, choice });
  return (
    <dialog ref={dialog} className="connect vote-popup" aria-labelledby="vote-title" onClose={onClose}>
      <h2 id="vote-title">{vote.name} asks you to vote</h2>
      <p className="vote-question">{vote.question}</p>
      <div className="vote-buttons">
        {vote.choices.map((choice) => (
          <button key={choice} type="button" disabled={busy} onClick={() => cast(choice)}>
            {choice}
          </button>
        ))}
      </div>
      <p className="muted">The vote ends at {hhmm(vote.ends_at)}, or once everyone has voted.</p>
      {error && (
        <p className="chat-error" role="alert">
          {error}
        </p>
      )}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
          Not now
        </button>
      </div>
    </dialog>
  );
}

// A question line's vote: while one is open, when it ends and, for whoever has not voted, a button to vote; else, on a
// line that asks something, the icon that puts it to a vote.
function LineVote({ m, vote, login, onStart }: { m: ChatMessage; vote: OpenVote | undefined; login: string; onStart: () => void }) {
  if (vote)
    return (
      <span className="chat-vote-open">
        Voting until {hhmm(vote.ends_at)}
        {!vote.voted.includes(login) && (
          <button type="button" onClick={() => showVote(vote.id)}>
            Vote
          </button>
        )}
      </span>
    );
  if (!looksLikeQuestion(m.text)) return null;
  return (
    <button type="button" className="chat-vote-start" title="Click to put this question to a vote" aria-label="Put this question to a vote" onClick={onStart}>
      <VoteIcon />
    </button>
  );
}

// A closed vote's result: the question, then a bar per choice (most votes first, longest bar for the leader) with its count and, beneath, who chose it, then who did not vote.
function VoteLine({ m, name }: { m: ChatMessage; name: ReactNode }) {
  const v = m.vote;
  const tallies = v ? [...v.tallies].sort((a, b) => b.voters.length - a.voters.length) : [];
  const most = tallies[0]?.voters.length || 1;
  return (
    <li className="chat-line chat-vote">
      <div className="chat-meta">
        {name} <span>vote result · {v?.timed_out ? "time ran out" : "everyone voted"}</span> <time dateTime={m.at}>{hhmm(m.at)}</time>
      </div>
      {v && (
        <>
          <p className="vote-question">{v.question}</p>
          <ul className="vote-tallies">
            {tallies.map((t) => (
              <li key={t.choice}>
                <div className="vote-row">
                  <span className="vote-choice">{t.choice}</span>
                  <span className="vote-bar" aria-hidden="true">
                    <span className="vote-bar-fill" style={{ width: `${(t.voters.length / most) * 100}%` }} />
                  </span>
                  <span className="vote-count">{votes(t.voters.length)}</span>
                </div>
                {t.voters.length > 0 && <p className="vote-voters muted">{t.voters.join(", ")}</p>}
              </li>
            ))}
          </ul>
          {v.missed.length > 0 && <p className="vote-missed muted">Did not vote: {v.missed.join(", ")}</p>}
        </>
      )}
    </li>
  );
}

type ChatLineProps = {
  m: ChatMessage;
  tone: string;
  owner: boolean;
  ownerName: string;
  shown: ShownPane | null;
  busy: boolean;
  // The open vote on this line, if any, and the login of this window's person.
  vote: OpenVote | undefined;
  login: string;
  onForward: () => void;
  onStartVote: () => void;
};

function ChatLine({ m, tone, owner, ownerName, shown, busy, vote, login, onForward, onStartVote }: ChatLineProps) {
  const name = <span className={`chat-name tone-${tone}`}>{m.name}</span>;
  if (m.kind === "vote") return <VoteLine m={m} name={name} />;
  return (
    <li className={`chat-line chat-${m.kind}`}>
      <div className="chat-meta">
        {name} <time dateTime={m.at}>{hhmm(m.at)}</time> <LineVote m={m} vote={vote} login={login} onStart={onStartVote} />
      </div>
      <ChatText text={m.text} />
      {m.kind === "claude" &&
        (owner ? (
          shown?.pane && (
            <button className="chat-forward" disabled={busy} onClick={onForward}>
              Send to Claude in {shown.name}
            </button>
          )
        ) : (
          <p className="chat-forward muted">{ownerName} can send this to Claude</p>
        ))}
    </li>
  );
}

// A message's text, and the images sent with it (their paths, one per line after the text, as withImages joins them).
function ChatText({ text }: { text: string }) {
  const { text: words, images } = splitImages(text);
  return (
    <div className="chat-text">
      {words && <Markdown text={withQueueLinks(words)} />}
      {images.length > 0 && (
        <div className="log-images">
          {images.map((i) => (
            <AttachmentImage key={i} source={i} />
          ))}
        </div>
      )}
    </div>
  );
}

// The chat as a drawer from the right, and Back to chat after a link out of it (the phone shows that button only).
// The vote popup shows whether the drawer is open or not.
export function ChatDrawer({ shared, projects, selected, onProject }: { shared: SharedChatState; projects: ChatProject[]; selected?: string | null; onProject: (id: string) => void }) {
  return (
    <>
      {shared.open ? (
        <>
          <div className="chat-backdrop" onClick={() => shared.setOpen(false)} />
          <SharedChat shared={shared} projects={projects} selected={selected} drawer onProject={onProject} />
        </>
      ) : (
        shared.back && (
          <button className="back-to-chat" onClick={shared.reopen}>
            ‹ Back to chat
          </button>
        )
      )}
      <VotePopup chat={shared.chat} reload={shared.reload} />
    </>
  );
}
