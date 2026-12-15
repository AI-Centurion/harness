// The chat the owner shares with the people they invite, and the Claude in it, which reads only the conversations
// someone delivers to it (src-tauri/src/chat.rs, commands/shared.rs). Under the queue on a desktop, and a drawer on the
// phone or where no queue shows; the sidebar's Collaborate button or the phone's top bar opens it.
import { createContext, type FormEvent, type MouseEvent, type ReactNode, type RefObject, useContext, useEffect, useRef, useState } from "react";
import { ResizeHandle } from "./app/ResizeHandle";
import { InviteDialog } from "./dialogs";
import { MicButton, useDictation } from "./dictation";
import { TalkIcon, VoteIcon } from "./icons";
import { AddImageButton, ImageField, useImages, withImages } from "./images";
import { AttachmentImage, Markdown, splitImages } from "./markdown";
import { isReadOnly, useMe, type Whoami } from "./sharing";
import { invoke, poll } from "./transport";
import { Fold } from "./queue";
import { openLink, QUEUE_LINK, useDialogButton, usePhone } from "./util";

// What the main pane can show and Deliver can give Claude (commands/shared/panes.rs). `log` and `assistant` are
// conversations, delivered a line at a time; the others are delivered whole, each delivery replacing the last.
export type PaneKind = "log" | "assistant" | "brief" | "archived" | "pr" | "branch-diff" | "file" | "artifact" | "metrics";
// `link`: the queue item or pull request the delivery was of, where it has one.
export type DeliveryLine = { id: number; kind: PaneKind; key: string; name: string; link: string | null; entries: number; last_time: string };
export type ChatMessage = {
  id: number;
  // A Tailscale login, `owner` or `claude`.
  author: string;
  name: string;
  text: string;
  at: string;
  kind: "message" | "claude" | "delivery" | "withdrawn" | "vote";
  delivery: DeliveryLine | null;
  // The result a `vote` line shows.
  vote: VoteResult | null;
};
// A question put to a vote and not yet closed: `message_id` is its chat line, `name` who started it, and `voted` the
// logins of those who have voted.
export type OpenVote = { id: number; message_id: number; question: string; choices: string[]; name: string; ends_at: string; voted: string[] };
// How a vote ended: each choice with the names of those who chose it and, when the time ran out first, who did not vote.
export type VoteResult = { question: string; timed_out: boolean; tallies: { choice: string; voters: string[] }[]; missed: string[] };
// A pane Claude has: a conversation up to `last_time`, or anything else as it was at `last_time`.
export type Holding = { kind: PaneKind; key: string; name: string; last_time: string };
export type Invite = { login: string; name: string; added_at: string };
// `sharing`: the owner has not switched sharing off in Settings.
export type Chat = { messages: ChatMessage[]; holdings: Holding[]; invites: Invite[]; votes: OpenVote[]; sharing: boolean };

export const NO_CHAT: Chat = { messages: [], holdings: [], invites: [], votes: [], sharing: false };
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

// What the main pane shows, which Deliver gives Claude: `key` names it to the back end (panes.rs), `name` to people,
// and `pane` is the tmux pane of a conversation's agent, which Send to Claude types into.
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
const LOG_KINDS: PaneKind[] = ["log", "assistant"];

// How a delivery line names what was delivered, before its name.
export const KIND_WORDS: Record<PaneKind, string> = {
  log: "the conversation",
  assistant: "the conversation",
  brief: "the item",
  archived: "the archived item",
  pr: "the pull request",
  "branch-diff": "the branch's changes to",
  file: "the file",
  artifact: "the artifact",
  metrics: "the metrics of",
};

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

// Where a link in the chat leads: `queue` for an item, `pane` for anything else delivered (a conversation, a pull request).
export type ChatLeave = "queue" | "pane";

// `drawer`: a drawer from the right, not under the queue. Under the queue, `project` is the project whose queue it is: the
// chat's open state and height are kept for it.
export function SharedChat({ chat, reload, project = "", drawer = false, onLeave }: { chat: Chat; reload: () => void; project?: string; drawer?: boolean; onLeave?: (to: ChatLeave) => void }) {
  const me = useMe();
  const phone = usePhone();
  const owner = !isReadOnly(me);
  const shown = useShownPane();
  const people = chatPeople(me, chat.invites);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [inviting, setInviting] = useState(false);
  const [voting, setVoting] = useState<ChatMessage | null>(null);
  const ending = useDialogButton();
  const { height, setHeight, save } = useChatHeight(project);
  const fold = useChatOpen(project);
  const open = drawer || fold.open;
  const box = useRef<HTMLElement>(null);
  const list = useRef<HTMLOListElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const dictation = useDictation(field, text, setText, setError);
  // Not kept with the project, as the text is not: a guest would read the owner's.
  const pictures = useImages(field);
  const count = chat.messages.length;
  const toBottom = () => void list.current?.scrollTo?.(0, list.current.scrollHeight);
  useEffect(toBottom, [count]);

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
  const deliver = () => shown && run(() => invoke("deliver_to_claude", { kind: shown.kind, key: shown.key, name: shown.name }));
  const withdraw = (h: Holding) => run(() => invoke("withdraw_delivery", { kind: h.kind, key: h.key }));
  const end = () => run(() => invoke("end_chat"));
  const forward = (m: ChatMessage) => shown?.pane && run(() => invoke("send_chat_to_claude", { id: m.id, pane: shown.pane }));
  async function send(e: FormEvent) {
    e.preventDefault();
    dictation.cancel();
    if (await run(() => invoke("post_chat", { text: withImages(text, pictures.images) }))) {
      setText("");
      pictures.clear();
    }
  }
  function leave(e: MouseEvent) {
    const a = (e.target as Element).closest("a");
    if (a?.getAttribute("href")?.startsWith(QUEUE_LINK)) onLeave?.("queue");
    else if (a?.dataset.pane) onLeave?.("pane");
  }

  return (
    <section ref={box} id="chat" className={drawer ? "chat drawer" : "chat"} data-open={open} aria-label="Collaborate" style={height && !drawer && open ? { height } : undefined}>
      {!drawer && open && <ResizeHandle label="Collaborate height" side="bottom" value={height ?? box.current?.offsetHeight ?? 0} min={MIN_HEIGHT} max={innerHeight - MIN_HEIGHT} set={setHeight} done={save} />}
      <header className="chat-head">
        <h2>{drawer ? "Collaborate" : <button aria-expanded={open} aria-controls="chat-body" onClick={fold.toggle}>Collaborate</button>}</h2>
        {open && (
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
            {owner && !phone && (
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
        <div className="chat-claude-bar">
          <button className="chat-deliver" disabled={!shown || busy} title={shown ? undefined : "Open a conversation, item, pull request or file to deliver it"} onClick={deliver}>
            {phone ? "Deliver this to Claude" : "Deliver pane contents to Claude"}
          </button>
          {chat.holdings.length > 0 && <span className="muted">Claude has:</span>}
          {chat.holdings.map((h) => (
            <span key={`${h.kind} ${h.key}`} className="chat-holding">
              {h.name}{" "}
              <span className="muted">
                {LOG_KINDS.includes(h.kind) ? "to" : "at"} {hhmm(h.last_time)}
              </span>
              <button aria-label={`Withdraw ${h.name} from Claude`} disabled={busy} onClick={() => withdraw(h)}>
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
        {/* Again once a message's image has loaded, as it makes the list taller. */}
        <ol className="chat-messages" ref={list} onClickCapture={leave} onLoadCapture={toBottom}>
          {chat.messages.map((m) => (
            <ChatLine
              key={m.id}
              m={m}
              tone={tone(m.author, chat.invites)}
              owner={owner}
              ownerName={ownerName(me)}
              shown={shown}
              busy={busy}
              vote={chat.votes.find((v) => v.message_id === m.id)}
              login={me.login}
              onForward={() => forward(m)}
              onStartVote={() => setVoting(m)}
            />
          ))}
        </ol>
        <form className="chat-send" onSubmit={send} onDragOver={(e) => e.preventDefault()} onDrop={pictures.onDrop}>
          <ImageField state={pictures} disabled={busy} />
          <AddImageButton state={pictures} disabled={busy} />
          <MicButton dictation={dictation} disabled={busy} />
          <input ref={field} aria-label="Message" placeholder={placeholder(me, people)} value={text} onChange={(e) => (dictation.cancel(), setText(e.target.value))} onPaste={pictures.onPaste} />
          <button disabled={busy || (!text.trim() && !pictures.ready) || pictures.uploading}>{pictures.uploading ? "Uploading…" : "Send"}</button>
        </form>
      </Fold>
      {inviting && <InviteDialog onClose={() => (setInviting(false), reload())} />}
      {ending.open && <EndChatDialog onEnd={end} onClose={ending.close} />}
      {voting && <StartVoteDialog m={voting} onStarted={reload} onClose={() => setVoting(null)} />}
      {!drawer && <VotePopup chat={chat} reload={reload} />}
    </section>
  );
}

// Confirms ending the chat, saying everything it deletes first. Cancel comes first, so Enter on opening does not end it.
// `onEnd` answers whether it ended; when it did not, the chat shows the error and the dialog stays.
function EndChatDialog({ onEnd, onClose }: { onEnd: () => Promise<boolean>; onClose: () => void }) {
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
      <h2 id="end-chat-title">End the chat?</h2>
      <p>Ending the chat cannot be undone. It:</p>
      <ul className="end-chat-effects">
        <li>deletes every message in the chat</li>
        <li>withdraws everything delivered to Claude</li>
        <li>stops the chat's Claude, so the next @Claude starts a new one that knows nothing of this chat</li>
        <li>removes every invite, so the people you invited can no longer read Harness until you invite them again</li>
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
    call("start_vote", { messageId: m.id, choices, minutes: Number(minutes) });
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

// Asks this window's person to vote, one open vote at a time, in each they have not voted in. Not now, or Escape, puts
// a vote aside until its line's Vote button is pressed (VOTE_EVENT).
export function VotePopup({ chat, reload }: { chat: Chat; reload: () => void }) {
  const me = useMe();
  const [aside, setAside] = useState<number[]>([]);
  useEffect(() => {
    const show = (e: Event) => setAside((ids) => ids.filter((id) => id !== (e as CustomEvent<number>).detail));
    addEventListener(VOTE_EVENT, show);
    return () => removeEventListener(VOTE_EVENT, show);
  }, []);
  const vote = chat.votes.find((v) => !v.voted.includes(me.login) && !aside.includes(v.id));
  return vote ? <VoteDialog key={vote.id} vote={vote} onVoted={reload} onClose={() => setAside((ids) => [...ids, vote.id])} /> : null;
}

function VoteDialog({ vote, onVoted, onClose }: { vote: OpenVote; onVoted: () => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { busy, error, call } = useDialogCall(dialog, onVoted);
  useEffect(() => dialog.current?.showModal(), []);
  const cast = (choice: string) => call("cast_vote", { voteId: vote.id, choice });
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

// A closed vote's result: the question, then each choice with its count and who chose it, then who did not vote.
function VoteLine({ m, name }: { m: ChatMessage; name: ReactNode }) {
  const v = m.vote;
  return (
    <li className="chat-line chat-vote">
      <div className="chat-meta">
        {name} <span>vote result · {v?.timed_out ? "time ran out" : "everyone voted"}</span> <time dateTime={m.at}>{hhmm(m.at)}</time>
      </div>
      {v && (
        <>
          <p className="vote-question">{v.question}</p>
          <ul className="vote-tallies">
            {v.tallies.map((t) => (
              <li key={t.choice}>
                <span className="vote-choice">{t.choice}</span> <span className="vote-count">{votes(t.voters.length)}</span> {t.voters.length > 0 && <span className="muted">{t.voters.join(", ")}</span>}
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
  if (m.kind === "delivery" || m.kind === "withdrawn") {
    const d = m.delivery;
    return (
      <li className="chat-line chat-delivery">
        {name} {m.kind === "delivery" ? "delivered" : "withdrew"} {d ? <>{KIND_WORDS[d.kind]} <DeliveryLink d={d} /></> : "a pane"} {m.kind === "delivery" ? "to" : "from"} Claude · {hhmm(m.at)}
      </li>
    );
  }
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

// What a delivery line names: a conversation opens in its pane, an item or pull request at its link, anything else is
// only named.
function DeliveryLink({ d }: { d: DeliveryLine }) {
  if (d.kind === "log")
    return (
      <a href="#" data-pane={d.key} onClick={(e) => (e.preventDefault(), openConversation(d.key.split("/")[0]))}>
        {d.name}
      </a>
    );
  if (d.link)
    return (
      <a href={d.link} data-pane={d.key} onClick={(e) => (e.preventDefault(), openLink(d.link!, e.metaKey))}>
        {d.name}
      </a>
    );
  return <>{d.name}</>;
}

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
// The vote popup shows whether the drawer is open or not.
export function ChatDrawer({ shared }: { shared: ReturnType<typeof useSharedChat> }) {
  return (
    <>
      {shared.open ? (
        <>
          <div className="chat-backdrop" onClick={() => shared.setOpen(false)} />
          <SharedChat chat={shared.chat} reload={shared.reload} drawer onLeave={shared.leave} />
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
