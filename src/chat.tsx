// The chat the owner shares with the people they invite, and the Claude in it, which reads only the conversations
// someone delivers to it (src-tauri/src/chat.rs, commands/shared.rs). Under the queue on a desktop, and a drawer on the
// phone or where no queue shows; the sidebar's Chat button or the phone's top bar opens it.
import { createContext, type FormEvent, type MouseEvent, useContext, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { ResizeHandle } from "./app/ResizeHandle";
import { InviteDialog } from "./dialogs";
import { TalkIcon } from "./icons";
import { Markdown } from "./markdown";
import { isReadOnly, useMe, type Whoami } from "./sharing";
import { invoke, poll } from "./transport";
import { Fold } from "./queue";
import { phoneLayout, QUEUE_LINK } from "./util";

export type DeliveryLine = { id: number; session_id: string; transcript: string; conversation: string; entries: number; last_time: string };
export type ChatMessage = {
  id: number;
  // A Tailscale login, `owner` or `claude`.
  author: string;
  name: string;
  text: string;
  at: string;
  kind: "message" | "claude" | "delivery" | "withdrawn";
  delivery: DeliveryLine | null;
};
// A conversation Claude has, up to `last_time`.
export type Holding = { session_id: string; transcript: string; conversation: string; last_time: string };
export type Invite = { login: string; name: string; added_at: string };
// `sharing`: the owner has not switched sharing off in Settings.
export type Chat = { messages: ChatMessage[]; holdings: Holding[]; invites: Invite[]; sharing: boolean };

export const NO_CHAT: Chat = { messages: [], holdings: [], invites: [], sharing: false };
export const CHAT_POLL_MS = 3000;

// The chat, read every 3 seconds.
export function useChat() {
  const [chat, setChat] = useState<Chat>(NO_CHAT);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    const load = () => poll<Chat>("chat_messages").then((c) => live && setChat(c), () => {});
    load();
    const timer = setInterval(load, CHAT_POLL_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [tick]);
  return { chat, reload: () => setTick((t) => t + 1) };
}

// A guest always has the chat; the owner has it unless they switched sharing off in Settings.
export const chatShown = (me: Whoami, chat: Chat) => isReadOnly(me) || chat.sharing;

// The conversation the main pane shows, which Deliver gives Claude and which Send to Claude types into.
export type ShownLog = { sessionId: string; transcript: string; name: string; pane: string | null };
export const ShownLogContext = createContext<[ShownLog | null, (log: ShownLog | null) => void]>([null, () => {}]);
export const useShownLog = () => useContext(ShownLogContext)[0];

// Tells the chat that `log` is shown, until it is not.
export function useShowLog(log: ShownLog | null) {
  const set = useContext(ShownLogContext)[1];
  const key = log && JSON.stringify(log);
  useEffect(() => {
    if (!key) return;
    set(JSON.parse(key) as ShownLog);
    return () => set(null);
  }, [key]);
}

// A delivery line's link: App opens the conversation (useNotificationTargets).
export const CONVERSATION_LINK_EVENT = "harness-conversation-link";
export const openConversation = (sessionId: string) => dispatchEvent(new CustomEvent(CONVERSATION_LINK_EVENT, { detail: sessionId }));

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
  const host = { login: "owner", name: ownerName(me), note: isReadOnly(me) ? "host" : "you", tone: "owner" };
  const guests = invites.map((i) => ({ login: i.login, name: i.name, note: i.login === me.login ? "you · read access" : "read access", tone: tone(i.login, invites) }));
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

// `text` with each queue item number (T103) outside code made a link to the item.
export function withQueueLinks(text: string) {
  return text
    .split(/(```[\s\S]*?```|`[^`\n]*`)/)
    .map((part, i) => (i % 2 ? part : part.replace(/(?<![\w[/])T(\d+)(?![\w\]])/g, `[T$1](${QUEUE_LINK}$1)`)))
    .join("");
}

const SEEN_KEY = "chatSeen";

// How many messages others posted since the chat was last open; none while it is open.
export function useChatUnread(chat: Chat, me: Whoami, open: boolean) {
  const last = chat.messages[chat.messages.length - 1]?.id ?? 0;
  const [seen, setSeen] = useState(() => Number(localStorage.getItem(SEEN_KEY)) || 0);
  useEffect(() => {
    if (!open || last <= seen) return;
    localStorage.setItem(SEEN_KEY, String(last));
    setSeen(last);
  }, [open, last, seen]);
  return open ? 0 : chat.messages.filter((m) => m.id > seen && m.author !== me.login).length;
}

// The sidebar's Chat button, beside Settings, with the number of unread messages.
export function ChatSidebarButton({ unread, onOpen }: { unread: number; onOpen: () => void }) {
  return (
    <button className="chat-sidebar-open" aria-label={unread ? `Chat, ${unread} unread` : "Chat"} aria-controls="chat" onClick={onOpen}>
      <TalkIcon /> Chat
      {unread > 0 && <span className="chat-unread">{unread}</span>}
    </button>
  );
}

// The phone's top-bar button that opens the chat drawer, with the number of unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" aria-label={unread ? `Chat, ${unread} unread` : "Chat"} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      {unread > 0 && <span className="chat-unread">{unread}</span>}
    </button>
  );
}

const MIN_HEIGHT = 120;

// Whether the chat under a project's queue is open (kept in localStorage per project, open until closed).
function useChatOpen(project: string) {
  const key = `queueChat:${project}`;
  const [open, setOpen] = useState(() => localStorage.getItem(key) !== "0");
  const toggle = () => {
    localStorage.setItem(key, open ? "0" : "1");
    setOpen(!open);
  };
  return { open, toggle };
}

// The chat's height under a project's queue, dragged by its top edge and kept per project; null for half the column.
function useChatHeight(project: string) {
  const key = `chatHeight:${project}`;
  const [height, setHeight] = useState<number | null>(() => Number(localStorage.getItem(key)) || null);
  const save = () => height && localStorage.setItem(key, String(height));
  return { height, setHeight, save };
}

// Where a link in the chat leads: `queue` for an item, `conversation` for a delivered conversation.
export type ChatLeave = "queue" | "conversation";

// `drawer`: a drawer from the right, not under the queue. Under the queue, `project` is the project whose queue it is: the
// chat's open state and height are kept for it.
export function SharedChat({ chat, reload, project = "", drawer = false, onLeave }: { chat: Chat; reload: () => void; project?: string; drawer?: boolean; onLeave?: (to: ChatLeave) => void }) {
  const me = useMe();
  const phone = usePhone();
  const owner = !isReadOnly(me);
  const shown = useShownLog();
  const people = chatPeople(me, chat.invites);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [inviting, setInviting] = useState(false);
  const { height, setHeight, save } = useChatHeight(project);
  const fold = useChatOpen(project);
  const open = drawer || fold.open;
  const box = useRef<HTMLElement>(null);
  const list = useRef<HTMLOListElement>(null);
  const count = chat.messages.length;
  useEffect(() => void list.current?.scrollTo?.(0, list.current.scrollHeight), [count]);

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
  const deliver = () => shown && run(() => invoke("deliver_to_claude", { sessionId: shown.sessionId, transcript: shown.transcript, conversation: shown.name }));
  const withdraw = (h: Holding) => run(() => invoke("withdraw_delivery", { sessionId: h.session_id, transcript: h.transcript }));
  const forward = (m: ChatMessage) => shown?.pane && run(() => invoke("send_chat_to_claude", { id: m.id, pane: shown.pane }));
  async function send(e: FormEvent) {
    e.preventDefault();
    if (await run(() => invoke("post_chat", { text }))) setText("");
  }
  function leave(e: MouseEvent) {
    const a = (e.target as Element).closest("a");
    if (a?.dataset.conversation) onLeave?.("conversation");
    else if (a?.getAttribute("href")?.startsWith(QUEUE_LINK)) onLeave?.("queue");
  }

  return (
    <section ref={box} id="chat" className={drawer ? "chat drawer" : "chat"} data-open={open} aria-label="Chat" style={height && !drawer && open ? { height } : undefined}>
      {!drawer && open && <ResizeHandle label="Chat height" side="bottom" value={height ?? box.current?.offsetHeight ?? 0} min={MIN_HEIGHT} max={innerHeight - MIN_HEIGHT} set={setHeight} done={save} />}
      <header className="chat-head">
        <h2>{drawer ? "Chat" : <button aria-expanded={open} aria-controls="chat-body" onClick={fold.toggle}>Chat</button>}</h2>
        <ul className="chat-people">
          {people.map((p) => (
            <li key={p.login} className={`chat-chip tone-${p.tone}`}>
              {p.name} <span>{p.note}</span>
            </li>
          ))}
          <li className="chat-chip tone-claude">
            Claude <span>reads what you deliver</span>
          </li>
        </ul>
        {owner && !phone && (
          <button className="chat-invite" onClick={() => setInviting(true)}>
            Invite
          </button>
        )}
      </header>
      <Fold open={open} id="chat-body">
        <div className="chat-claude-bar">
          <button className="chat-deliver" disabled={!shown || busy} title={shown ? undefined : "Open a conversation to deliver it"} onClick={deliver}>
            {phone ? "Deliver this conversation to Claude" : "Deliver pane contents to Claude"}
          </button>
          {chat.holdings.length > 0 && <span className="muted">Claude has:</span>}
          {chat.holdings.map((h) => (
            <span key={`${h.session_id} ${h.transcript}`} className="chat-holding">
              {h.conversation} <span className="muted">to {hhmm(h.last_time)}</span>
              <button aria-label={`Withdraw ${h.conversation} from Claude`} disabled={busy} onClick={() => withdraw(h)}>
                ×
              </button>
            </span>
          ))}
        </div>
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        {owner && !chat.invites.length && !chat.messages.length && (
          <p className="chat-empty muted">
            {phone ? "Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac." : "Nobody is invited yet. Invite people on your Tailscale network to read Harness and chat here."}
          </p>
        )}
        <ol className="chat-messages" ref={list} onClickCapture={leave}>
          {chat.messages.map((m) => (
            <ChatLine key={m.id} m={m} tone={tone(m.author, chat.invites)} owner={owner} ownerName={ownerName(me)} shown={shown} busy={busy} onForward={() => forward(m)} />
          ))}
        </ol>
        <form className="chat-send" onSubmit={send}>
          <input aria-label="Message" placeholder={placeholder(me, people)} value={text} onChange={(e) => setText(e.target.value)} />
          <button disabled={busy || !text.trim()}>Send</button>
        </form>
      </Fold>
      {inviting && <InviteDialog onClose={() => (setInviting(false), reload())} />}
    </section>
  );
}

function ChatLine({ m, tone, owner, ownerName, shown, busy, onForward }: { m: ChatMessage; tone: string; owner: boolean; ownerName: string; shown: ShownLog | null; busy: boolean; onForward: () => void }) {
  const name = <span className={`chat-name tone-${tone}`}>{m.name}</span>;
  if (m.kind === "delivery" || m.kind === "withdrawn") {
    const d = m.delivery;
    const link = d ? (
      <a href="#" data-conversation={d.session_id} onClick={(e) => (e.preventDefault(), openConversation(d.session_id))}>
        {d.conversation}
      </a>
    ) : (
      "a conversation"
    );
    return (
      <li className="chat-line chat-delivery">
        {name} {m.kind === "delivery" ? "delivered" : "withdrew"} {link} {m.kind === "delivery" ? "to" : "from"} Claude · {hhmm(m.at)}
      </li>
    );
  }
  return (
    <li className={`chat-line chat-${m.kind}`}>
      <div className="chat-meta">
        {name} <time dateTime={m.at}>{hhmm(m.at)}</time>
      </div>
      <div className="chat-text">
        <Markdown text={withQueueLinks(m.text)} />
      </div>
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

// Whether the window has the phone layout, following changes: the chat moves between the queue and a drawer.
export const usePhone = () =>
  useSyncExternalStore(
    (changed) => (phoneLayout.addEventListener("change", changed), () => phoneLayout.removeEventListener("change", changed)),
    () => phoneLayout.matches,
  );

// The chat's state for App: the chat itself, whether it shows, its drawer, its unread count, and the Back to chat button
// that a link followed out of the drawer leaves. `embedded`: the chat shows under the queue, so it counts as read.
export function useSharedChat(me: Whoami, embedded: boolean, openQueue: () => void, closeQueue: () => void) {
  const { chat, reload } = useChat();
  const [open, setOpen] = useState(false);
  const [back, setBack] = useState(false);
  const unread = useChatUnread(chat, me, open || embedded);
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
  return { chat, reload, on: chatShown(me, chat), open, setOpen, back, unread, leave, reopen };
}

// The chat as a drawer from the right, and Back to chat after a link out of it (the phone shows that button only).
export function ChatDrawer({ shared }: { shared: ReturnType<typeof useSharedChat> }) {
  if (shared.open)
    return (
      <>
        <div className="chat-backdrop" onClick={() => shared.setOpen(false)} />
        <SharedChat chat={shared.chat} reload={shared.reload} drawer onLeave={shared.leave} />
      </>
    );
  return shared.back ? (
    <button className="back-to-chat" onClick={shared.reopen}>
      ‹ Back to chat
    </button>
  ) : null;
}
