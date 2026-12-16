import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { CHAT_POLL_MS, CHAT_VIEW_EVENT, NO_CHATS, followView, useChats, useFollowView, type ChatInfo, type ChatList } from "../chat";
import { backend, calls, QUEUE_JUMP, BILLING, FULL, LIST, live } from "./chat.helpers";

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
