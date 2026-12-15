// The chats the owner runs with the people they invite (src-tauri/src/chat.rs, commands/shared.rs). Each chat is about
// the projects in its context, and has its own Claude, which reads only those projects (tools/chat.rs); the people
// invited to it read only those projects too (guest.rs). Under the queue on a desktop, and a drawer on the phone or
// where no queue shows; the phone's top bar opens it.
import { createContext, type FormEvent, type MouseEvent, useContext, useEffect, useRef, useState } from "react";
import { ResizeHandle } from "./app/ResizeHandle";
import { ChatContextDialog, InviteDialog } from "./dialogs";
import { MicButton, useDictation } from "./dictation";
import { TalkIcon } from "./icons";
import { AddImageButton, ImageField, useImages, withImages } from "./images";
import { AttachmentImage, Markdown, splitImages } from "./markdown";
import { isReadOnly, useMe, type Whoami } from "./sharing";
import { invoke, poll } from "./transport";
import { Fold } from "./queue";
import { QUEUE_LINK, useDialogButton, usePhone } from "./util";

// What the main pane can show (useShowPane): Send to Claude types into the pane of a conversation's agent.
export type PaneKind = "log" | "assistant" | "brief" | "archived" | "pr" | "branch-diff" | "file" | "artifact" | "metrics";
// What a chat's Claude last showed everyone in the chat (tools/chat.rs `set_view`): a project's page or metrics by its
// id, a queue item or archived item by its number, or a pull request as its repository folder, `#`, and its number.
export type ChatView = { kind: "project" | "brief" | "archived" | "pr" | "metrics"; key: string };
// `view_seq` counts the views shown, so each window follows a new one once.
export type ChatInfo = { id: number; title: string; created_at: string; projects: string[]; view: ChatView | null; view_seq: number };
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
  kind: "message" | "claude" | "added";
};
export type Invite = { login: string; name: string; added_at: string };
export type Chat = { chat: ChatInfo; messages: ChatMessage[]; invites: Invite[] };
// A project as the chat names it.
export type ChatProject = { id: string; name: string };

export const NO_CHATS: ChatList = { chats: [], sharing: false };
export const CHAT_POLL_MS = 3000;
// The chat tab last picked.
const TAB_KEY = "chatTab";

// `cmd`'s answer, read at once, every 3 seconds and on each new `tick`; null while `args` is null. A failed read keeps
// the last answer.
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
  return key === null ? null : value;
}

// The chats, the one whose tab is picked (else the first), and its messages.
export function useChats() {
  const [tick, setTick] = useState(0);
  const list = usePolled<ChatList>("list_chats", {}, tick) ?? NO_CHATS;
  const [picked, setPicked] = useState(() => Number(localStorage.getItem(TAB_KEY)) || 0);
  const current = list.chats.find((c) => c.id === picked) ?? list.chats.at(0) ?? null;
  const read = usePolled<Chat>("chat_messages", current && { chat: current.id }, tick);
  const pick = (id: number) => {
    localStorage.setItem(TAB_KEY, String(id));
    setPicked(id);
  };
  // A read of another tab's chat, still showing just after a switch, is not this one's.
  const chat = read?.chat.id === current?.id ? read : null;
  return { list, current, chat, pick, reload: () => setTick((t) => t + 1) };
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

// How many messages others posted in `chat` since it was last open; none while it is open.
export function useChatUnread(chat: Chat | null, me: Whoami, open: boolean) {
  const messages = chat?.messages ?? [];
  const key = `${SEEN_KEY}:${chat?.chat.id ?? 0}`;
  const last = messages[messages.length - 1]?.id ?? 0;
  const [seen, setSeen] = useState<Record<string, number>>({});
  const seenHere = seen[key] ?? (Number(localStorage.getItem(key)) || 0);
  useEffect(() => {
    if (!open || last <= seenHere) return;
    localStorage.setItem(key, String(last));
    setSeen((s) => ({ ...s, [key]: last }));
  }, [open, last, seenHere, key]);
  return open ? 0 : messages.filter((m) => m.id > seenHere && m.author !== me.login).length;
}

// The phone's top-bar button that opens the chat drawer, with the number of unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" aria-label={unread ? `Collaborate, ${unread} unread` : "Collaborate"} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      {unread > 0 && <span className="chat-unread">{unread}</span>}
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

// The chat's height under the queue, dragged by its top edge and kept; null for half the column.
function useChatHeight() {
  const key = "chatHeight";
  const [height, setHeight] = useState<number | null>(() => Number(localStorage.getItem(key)) || null);
  const save = () => height && localStorage.setItem(key, String(height));
  return { height, setHeight, save };
}

// Where a link in the chat leads: `queue` for an item, `pane` for a project opened from the chat's context.
export type ChatLeave = "queue" | "pane";

// The chats' state for App: the chats, the open tab's chat, whether they show, the drawer, the unread count, the Back
// to chat button that a link followed out of the drawer leaves, and `focus`: the open tab's chat while it is open and
// not minimised, whose projects alone the sidebar lists. `embedded`: the chat shows under the queue.
export function useSharedChat(me: Whoami, embedded: boolean, openQueue: () => void, closeQueue: () => void) {
  const chats = useChats();
  const fold = useChatOpen();
  const [open, setOpen] = useState(false);
  const [back, setBack] = useState(false);
  const on = chatShown(me, chats.list);
  const showing = embedded ? fold.open : open;
  const unread = useChatUnread(chats.chat, me, showing);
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
  const focus = on && showing ? chats.current : null;
  return { ...chats, fold, on, open, setOpen, back, unread, leave, reopen, focus };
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
  const [inviting, setInviting] = useState(false);
  // The context dialog: `new` to start a chat, `edit` to change the open one's projects.
  const [choosing, setChoosing] = useState<"new" | "edit" | null>(null);
  const ending = useDialogButton();
  const { height, setHeight, save } = useChatHeight();
  const open = drawer || shared.fold.open;
  const box = useRef<HTMLElement>(null);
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
      <header className="chat-head">
        <h2>{drawer ? "Collaborate" : <button aria-expanded={open} aria-controls="chat-body" onClick={shared.fold.toggle}>Collaborate</button>}</h2>
        {open && current && (
          <>
            <ul className="chat-people">
              {people.filter((p) => p.login !== me.login).map((p) => (
                <li key={p.login} className={`chat-chip tone-${p.tone}`}>
                  {p.name}
                  {p.note && <span> {p.note}</span>}
                </li>
              ))}
              <li className="chat-chip tone-claude">Claude</li>
            </ul>
            {owner && !phone && current.projects.length > 0 && (
              <button className="chat-invite" onClick={() => setInviting(true)}>
                Invite
              </button>
            )}
            {owner && (
              <button ref={ending.button} className="chat-end" disabled={busy} onClick={ending.show}>
                End chat
              </button>
            )}
          </>
        )}
      </header>
      <Fold open={open} id="chat-body">
        <ChatTabs chats={shared.list.chats} current={current} onPick={shared.pick} onNew={owner ? () => setChoosing("new") : undefined} />
        {current && <ChatContext chat={current} named={contextProjects(current, projects)} onProject={openProject} onEdit={owner ? () => setChoosing("edit") : undefined} />}
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        {hint && <p className="chat-empty muted">{hint}</p>}
        {/* Again once a message's image has loaded, as it makes the list taller. */}
        <ol className="chat-messages" ref={list} onClickCapture={leave} onLoadCapture={toBottom}>
          {messages.map((m) => (
            <ChatLine key={m.id} m={m} tone={tone(m.author, invites)} owner={owner} ownerName={ownerName(me)} shown={shown} busy={busy} onForward={() => forward(m)} />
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
      {inviting && current && <InviteDialog chat={current} onClose={() => (setInviting(false), reload())} />}
      {choosing && (
        <ChatContextDialog
          chat={choosing === "edit" ? current : null}
          projects={projects}
          start={choosing === "edit" ? current!.projects : selected ? [selected] : []}
          onDone={started}
          onClose={() => setChoosing(null)}
        />
      )}
      {ending.open && current && <EndChatDialog title={current.title} onEnd={end} onClose={ending.close} />}
    </section>
  );
}

// What an empty chat says: that there is no chat yet, or, to the owner, the next step to share this one.
function emptyHint(current: ChatInfo | null, owner: boolean, phone: boolean, started: boolean) {
  if (!current) return owner ? "No chats yet. Start one with New chat, about the projects you pick." : "You are not in any chat.";
  if (!owner) return null;
  if (!current.projects.length) return "Add a project to the chat to invite people to it. They read only the projects in it.";
  if (started) return null;
  return phone ? "Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac." : "Nobody is invited yet. Invite people on your Tailscale network to read this chat's projects and chat here.";
}

// A tab for each chat, and New chat for the owner.
function ChatTabs({ chats, current, onPick, onNew }: { chats: ChatInfo[]; current: ChatInfo | null; onPick: (id: number) => void; onNew?: () => void }) {
  return (
    <div className="chat-tabs" role="tablist" aria-label="Chats">
      {chats.map((c) => (
        <button key={c.id} role="tab" aria-selected={c.id === current?.id} className="chat-tab" onClick={() => onPick(c.id)}>
          {c.title}
        </button>
      ))}
      {onNew && (
        <button className="chat-new" onClick={onNew}>
          New chat
        </button>
      )}
    </div>
  );
}

// The projects in the open chat, each opening in the main pane, and for the owner the button that changes them.
function ChatContext({ chat, named, onProject, onEdit }: { chat: ChatInfo; named: ChatProject[]; onProject: (id: string) => void; onEdit?: () => void }) {
  return (
    <div className="chat-context">
      <span className="muted">Projects:</span>
      {named.map((p) => (
        <button key={p.id} className="chat-project" onClick={() => onProject(p.id)}>
          {p.name}
        </button>
      ))}
      {!named.length && <span className="muted">none yet</span>}
      {onEdit && (
        <button className="chat-context-edit" aria-label={`Choose the projects in ${chat.title}`} onClick={onEdit}>
          {named.length ? "Change" : "Add projects"}
        </button>
      )}
    </div>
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

function ChatLine({ m, tone, owner, ownerName, shown, busy, onForward }: { m: ChatMessage; tone: string; owner: boolean; ownerName: string; shown: ShownPane | null; busy: boolean; onForward: () => void }) {
  return (
    <li className={`chat-line chat-${m.kind}`}>
      <div className="chat-meta">
        <span className={`chat-name tone-${tone}`}>{m.name}</span> <time dateTime={m.at}>{hhmm(m.at)}</time>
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
export function ChatDrawer({ shared, projects, selected, onProject }: { shared: SharedChatState; projects: ChatProject[]; selected?: string | null; onProject: (id: string) => void }) {
  if (shared.open)
    return (
      <>
        <div className="chat-backdrop" onClick={() => shared.setOpen(false)} />
        <SharedChat shared={shared} projects={projects} selected={selected} drawer onProject={onProject} />
      </>
    );
  return shared.back ? (
    <button className="back-to-chat" onClick={shared.reopen}>
      ‹ Back to chat
    </button>
  ) : null;
}
