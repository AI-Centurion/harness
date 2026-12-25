// The follow session of the chat this window has open: who presents, who follows, and, while this window follows, what
// the presenter's window shows.
import { useSyncExternalStore } from "react";
import { connect, type Connection } from "./connection";
import { type FromMac, type Page, type Person, type Pointer } from "./messages";

export type FollowSession = {
  chat: number | null;
  you: number | null;
  presenter: number | null;
  people: Person[];
  // The presenter's page and the state of its parts, while following and allowed to see it.
  page: Page | null;
  pageNumber: number;
  states: Record<string, unknown>;
  // The presenter shows something this person may not see.
  hidden: boolean;
  // The presenter's own clicks and drags draw instead of working the app.
  drawing: boolean;
  // The presenter this person followed last, whom they can rejoin.
  followed: number | null;
};

const NONE: FollowSession = { chat: null, you: null, presenter: null, people: [], page: null, pageNumber: 0, states: {}, hidden: false, drawing: false, followed: null };

let session = NONE;
let connection: Connection | null = null;
// The chat open in this window, which the session moves to once this person neither presents nor follows.
let openChat: number | null = null;
// Whom to follow again once a lost connection is back, until the Mac says this person does.
let rejoin: number | null = null;
const listeners = new Set<() => void>();
const pointerListeners = new Set<(pointers: Pointer[]) => void>();

const me = (s: FollowSession) => s.people.find((p) => p.id === s.you);
const presents = (s: FollowSession) => s.presenter !== null && s.presenter === s.you;
const follows = (s: FollowSession) => s.presenter !== null && !presents(s) && !!me(s)?.following;

export const followSession = () => session;
export const isPresenting = () => presents(session);
export const isFollowing = () => follows(session);

export function subscribeFollow(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
export function onPointers(listener: (pointers: Pointer[]) => void) {
  pointerListeners.add(listener);
  return () => void pointerListeners.delete(listener);
}
export const useFollowSession = <T>(pick: (s: FollowSession) => T) => useSyncExternalStore(subscribeFollow, () => pick(session));
export const useIsFollowing = () => useFollowSession(follows);
export const useIsPresenting = () => useFollowSession(presents);

function change(next: Partial<FollowSession>) {
  session = { ...session, ...next };
  if (!presents(session)) session.drawing = false;
  if (follows(session)) session.followed = session.presenter;
  else if (session.page || session.hidden) Object.assign(session, { page: null, states: {}, hidden: false });
  listeners.forEach((l) => l());
  settle();
}

// Moves the session to the open chat. Someone presenting or following stays in theirs, so a look at another chat, or
// closing the chat on a phone, does not end it.
function settle() {
  if (session.chat !== openChat && !presents(session) && !follows(session) && rejoin === null) bind();
}
function bind() {
  connection?.close();
  rejoin = null;
  session = { ...NONE, chat: openChat };
  connection = openChat === null ? null : connect(openChat, receive, lost, () => isPresenting() || isFollowing());
  listeners.forEach((l) => l());
}

function lost() {
  rejoin = isFollowing() ? session.presenter : null;
  change({ you: null, presenter: null, people: [] });
}

function receive(message: FromMac) {
  if (message.people) {
    const presenter = message.presenter ?? null;
    if (rejoin !== presenter) rejoin = null;
    change({ people: message.people, you: message.you ?? null, presenter });
    if (follows(session)) rejoin = null;
    else if (rejoin !== null) send({ op: "follow" });
  }
  if (message.view && isFollowing()) {
    const { page, page_number, states } = message.view;
    if (page) change({ page, pageNumber: page_number, states: merged({}, states), hidden: false });
    else change({ states: merged(session.states, states) });
  }
  if (message.hidden && isFollowing()) change({ hidden: true, page: null, states: {} });
  if (message.pointers && (isPresenting() || message.page_number === session.pageNumber)) pointerListeners.forEach((l) => l(message.pointers!));
}

// `before` with `changed` in it; a null takes a state out. A state equal to the one shown stays the same object, so
// nothing draws again for it.
function merged(before: Record<string, unknown>, changed: Record<string, unknown>) {
  const next = { ...before };
  for (const [key, value] of Object.entries(changed)) {
    if (value === null) delete next[key];
    else next[key] = JSON.stringify(session.states[key]) === JSON.stringify(value) ? session.states[key] : value;
  }
  return next;
}

export const send = (message: object) => connection?.send(message);
export function setOpenChat(chat: number | null) {
  openChat = chat;
  settle();
}
// The session's chat ended, or this person is no longer in it.
export function leaveEndedChat() {
  if (openChat === session.chat) openChat = null;
  bind();
}
export const stopPresenting = () => send({ op: "stop_presenting" });
export const follow = () => send({ op: "follow" });
export const stopFollowing = () => send({ op: "stop_following" });
export const setDrawing = (drawing: boolean) => change({ drawing });
// The number of the page this window presents (publish.ts), which the cursors and lines on it are sent with.
export const setPageNumber = (pageNumber: number) => void (session = { ...session, pageNumber });
