import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useChatUnread, useSharedChat, type ChatInfo } from "../chat";
import { countUnreadConversations } from "./useSharedChat";
import { CHATS, GUEST_ME, OWNER_ME } from "../mock/shared";
import { type Whoami } from "../sharing";
import { WEEKLY, live } from "./chat.helpers";

// Chats as the back end lists them, each with its newest lines.
const recentOf = (id: number, lines: [number, string][]): ChatInfo => ({ ...CHATS[id - 1].info, recent: lines.map(([i, author]) => ({ id: i, author })) });

test("unread counts others' lines in each chat since it was last open, and the open chat's lines are marked seen", () => {
  const first = [recentOf(1, [[1, "daniel@adeptmind.ai"], [2, "claude"], [3, "priya@adeptmind.ai"]]), recentOf(2, [[5, "owner"], [9, "priya@adeptmind.ai"]]), recentOf(3, [])];
  localStorage.setItem("chatSeen:2", "5");
  const { result, rerender } = renderHook(({ chats, open }: { chats: ChatInfo[]; open: number | null }) => useChatUnread(chats, GUEST_ME, open), { initialProps: { chats: first, open: null as number | null } });
  expect(result.current).toEqual({ byChat: { 1: 2, 2: 1, 3: 0 }, seenAtOpen: 0 });
  rerender({ chats: first, open: 1 });
  expect(result.current).toEqual({ byChat: { 1: 0, 2: 1, 3: 0 }, seenAtOpen: 0 });
  expect(localStorage.getItem("chatSeen:1")).toBe("3");
  const later = [recentOf(1, [[3, "priya@adeptmind.ai"], [12, "owner"]]), ...first.slice(1)];
  rerender({ chats: later, open: null });
  expect(result.current.byChat[1]).toBe(1);
  rerender({ chats: later, open: 3 });
  expect(result.current.byChat).toEqual({ 1: 1, 2: 1, 3: 0 });
  expect(localStorage.getItem("chatSeen:3")).toBeNull();
  rerender({ chats: later, open: 9 });
  expect(result.current.byChat).toEqual({ 1: 1, 2: 1, 3: 0 });
});

test("the open chat keeps the last line seen before it showed, after its lines are marked seen, until it stops showing", () => {
  const chats = [recentOf(2, [[5, "owner"], [9, "priya@adeptmind.ai"]])];
  localStorage.setItem("chatSeen:2", "5");
  const { result, rerender } = renderHook(({ open }: { open: number | null }) => useChatUnread(chats, GUEST_ME, open), { initialProps: { open: null as number | null } });
  rerender({ open: 2 });
  expect(localStorage.getItem("chatSeen:2")).toBe("9");
  expect(result.current.seenAtOpen).toBe(5);
  rerender({ open: null });
  rerender({ open: 2 });
  expect(result.current.seenAtOpen).toBe(9);
});

test("the unread count is of conversations with any unread message, not of the messages", () => {
  expect(countUnreadConversations({ 1: 5, 2: 0, 3: 1 }, [{ unread: 2 }, { unread: 0 }])).toBe(3);
  expect(countUnreadConversations({}, [])).toBe(0);
});

function sharedHook(embedded: boolean, me: Whoami = GUEST_ME, sharing = true) {
  const openQueue = vi.fn();
  const closeQueue = vi.fn();
  live(me, sharing);
  const hook = renderHook(() => useSharedChat(me, embedded, openQueue, closeQueue, []));
  return { ...hook, openQueue, closeQueue };
}

test("in a drawer, leaving for an item opens the queue and leaves Back to chat, which reopens the chat", async () => {
  const { result, openQueue, closeQueue } = sharedHook(false);
  // Daniel has not read the others' five lines in Queue jump nor three in Billing launch.
  await waitFor(() => expect(result.current.unreadConversations).toBe(2));
  expect(result.current.unreadBy).toEqual({ 1: 5, 2: 3 });
  expect(result.current.on).toBe(true);
  expect(result.current.focus).toBeNull();
  act(() => result.current.setOpen(true));
  expect(result.current.unreadBy).toEqual({ 1: 0, 2: 3 });
  expect(result.current.unreadConversations).toBe(1);
  expect(result.current.focus?.title).toBe("Queue jump");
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
  expect(result.current.focus?.title).toBe("Queue jump");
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
