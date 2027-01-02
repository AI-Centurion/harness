// What useInbox asks the Mac: reading, ending, muting and opening a conversation.
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { backend, calls } from "../chat/chat.helpers";
import { inboxAnswersWith } from "../mock/inbox";
import { useInbox } from "./useInbox";

const MARIA = 1;
const TOM = 4;
afterEach(() => vi.restoreAllMocks());

async function inbox({ showing = false, owner = true } = {}) {
  backend(inboxAnswersWith(true));
  const onPicked = vi.fn();
  const { result } = renderHook(() => useInbox(owner, showing, MARIA, false, [], onPicked));
  if (owner) await waitFor(() => expect(result.current.current?.id).toBe(MARIA));
  return { result, onPicked };
}

test("the shown conversation is marked read once the window has focus", async () => {
  const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
  await inbox({ showing: true });
  expect(calls("read_inbox_conversation")).toEqual([]);
  focused.mockReturnValue(true);
  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(calls("read_inbox_conversation")).toEqual([{ conversation: MARIA }]);
});

test("ending or muting the picked conversation leaves none picked", async () => {
  const { result, onPicked } = await inbox();
  await act(() => result.current.end(MARIA));
  expect(calls("end_inbox_conversation")).toEqual([{ conversation: MARIA }]);
  await act(() => result.current.mute(MARIA));
  expect(calls("mute_inbox_conversation")).toEqual([{ conversation: MARIA, muted: true }]);
  expect(onPicked.mock.calls).toEqual([[null], [null]]);
});

test("ending or muting another conversation keeps the picked one", async () => {
  const { result, onPicked } = await inbox();
  await act(() => result.current.end(TOM));
  await act(() => result.current.mute(TOM));
  expect(onPicked).not.toHaveBeenCalled();
});

test("opening a conversation picks it", async () => {
  const { result, onPicked } = await inbox();
  await act(() => result.current.open(TOM));
  expect(calls("open_inbox_conversation")).toEqual([{ conversation: TOM }]);
  expect(onPicked).toHaveBeenCalledWith(TOM);
});

test("naming a contact gives the error, or null", async () => {
  const { result } = await inbox();
  expect(await act(() => result.current.nameContact(MARIA, "Maria Jones"))).toBeNull();
  backend({ name_inbox_contact: () => Promise.reject("Google is not connected.") });
  expect(await act(() => result.current.nameContact(MARIA, "Maria Jones"))).toBe("Google is not connected.");
});

test("a guest's window never asks for the messages", async () => {
  const { result } = await inbox({ owner: false });
  expect(result.current.conversations).toEqual([]);
  expect(calls("inbox_conversations")).toEqual([]);
});
